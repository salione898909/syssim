package main

import (
	"context"
	"database/sql"
	"encoding/json"
	"fmt"
	_ "github.com/lib/pq"
	"github.com/redis/go-redis/v9"
	"log"
	"net/http"
	"os"
	"strconv"
	"sync"
	"sync/atomic"
	"time"
)

func setting(key string, fallback, limit int) int {
	if os.Getenv(key) == "" {
		return fallback
	}
	n, err := strconv.Atoi(os.Getenv(key))
	if err != nil || n < 0 || n > limit {
		log.Fatal("bad ", key)
	}
	return n
}
func main() {
	db, err := sql.Open("postgres", "host=postgres user=postgres dbname=postgres sslmode=disable")
	if err != nil {
		log.Fatal(err)
	}
	acqMs := setting("DB_POOL_ACQUIRE_TIMEOUT_MS", 35, 60000)
	poolMax := setting("DB_POOL_MAX", 1, 64)
	if poolMax == 0 {
		log.Fatal("DB_POOL_MAX must be positive")
	}
	db.SetMaxOpenConns(poolMax)
	if _, err = db.Exec("CREATE TABLE IF NOT EXISTS orders(id integer PRIMARY KEY, price integer); INSERT INTO orders VALUES(1,99) ON CONFLICT DO NOTHING"); err != nil {
		log.Fatal(err)
	}
	redisMs := setting("REDIS_CLIENT_TIMEOUT_MS", 10, 60000)
	if redisMs == 0 {
		log.Fatal("REDIS_CLIENT_TIMEOUT_MS must be positive")
	}
	timeout := time.Duration(redisMs) * time.Millisecond
	cache := redis.NewClient(&redis.Options{Addr: "redis:6379", MaxRetries: -1, DialTimeout: timeout, ReadTimeout: timeout, WriteTimeout: timeout})
	workers := make(chan struct{}, 8)
	queue := make(chan struct{}, 40)
	var seq atomic.Uint64
	http.HandleFunc("/health", func(w http.ResponseWriter, r *http.Request) {
		if db.PingContext(r.Context()) != nil || cache.Set(r.Context(), "order:1", "99", 0).Err() != nil {
			w.WriteHeader(503)
			return
		}
		fmt.Fprint(w, "ready")
	})
	// Cache-only calibration. Never enter the DB fallback or admission path.
	http.HandleFunc("/probe-redis", func(w http.ResponseWriter, r *http.Request) {
		start := time.Now()
		err := cache.Get(r.Context(), "uncached").Err()
		w.Header().Set("X-Redis-Us", strconv.FormatInt(time.Since(start).Microseconds(), 10))
		w.Header().Set("X-Pool-Size", strconv.Itoa(cache.Options().PoolSize))
		if err == nil || err == redis.Nil {
			http.Error(w, "expected stopped redis", 409)
			return
		}
		w.Header().Set("X-Cache-State", "offline")
		w.WriteHeader(http.StatusNoContent)
	})
	http.HandleFunc("/api/order", func(w http.ResponseWriter, r *http.Request) {
		select {
		case queue <- struct{}{}:
			defer func() { <-queue }()
		default:
			w.WriteHeader(503)
			return
		}
		ctx, cancel := context.WithTimeout(r.Context(), 50*time.Millisecond)
		defer cancel()
		select {
		case workers <- struct{}{}:
		case <-ctx.Done():
			w.WriteHeader(503)
			return
		}
		i := seq.Add(1)
		// A fixed application work budget, shared by all requests.
		time.Sleep(12 * time.Millisecond)
		<-workers
		key := "order:1"
		if i%20 == 0 || r.Header.Get("X-SysSim-Probe") == "miss" {
			key = "uncached"
		}
		probe := r.Header.Get("X-SysSim-Probe") == "miss"
		start := time.Now()
		value, err := cache.Get(ctx, key).Result()
		if probe {
			w.Header().Set("X-Redis-Us", strconv.FormatInt(time.Since(start).Microseconds(), 10))
			if err == redis.Nil {
				w.Header().Set("X-Cache-State", "miss")
			} else if err != nil {
				w.Header().Set("X-Cache-State", "offline")
			}
		}
		if err != nil {
			acqCtx, stop := context.WithTimeout(ctx, time.Duration(acqMs)*time.Millisecond)
			conn, e := db.Conn(acqCtx)
			stop()
			if e != nil {
				w.WriteHeader(503)
				return
			}
			defer conn.Close()
			var dbStart time.Time
			if probe {
				dbStart = time.Now()
			}
			err = conn.QueryRowContext(ctx, "SELECT price FROM orders, pg_sleep(0.003) WHERE id=1").Scan(&value)
			if probe && err == nil {
				w.Header().Set("X-Db-Us", strconv.FormatInt(time.Since(dbStart).Microseconds(), 10))
			}
			if err != nil {
				w.WriteHeader(503)
				return
			}
		}
		fmt.Fprint(w, value)
	})
	// Optional upstream retries. Keep at zero when SysSim owns the retry loop.
	maxRetries := setting("MAX_RETRIES", 0, 10)
	pct := setting("RETRY_BUDGET_PCT", 100, 100)
	http.HandleFunc("/config", func(w http.ResponseWriter, _ *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		_ = json.NewEncoder(w).Encode(map[string]int{"workers": cap(workers), "max_in_flight": cap(queue), "redis_client_timeout_ms": redisMs, "pool_max": db.Stats().MaxOpenConnections, "acquire_timeout_ms": acqMs, "request_timeout_ms": 50, "max_retries": maxRetries, "retry_budget_pct": pct})
	})
	var mu sync.Mutex
	var primaries, retries []time.Time
	allow := func(primary bool) bool {
		if pct == 100 {
			return true
		}
		mu.Lock()
		defer mu.Unlock()
		now := time.Now()
		for _, q := range []*[]time.Time{&primaries, &retries} {
			for len(*q) > 0 && now.Sub((*q)[0]) >= time.Second {
				*q = (*q)[1:]
			}
		}
		if primary {
			primaries = append(primaries, now)
			return true
		}
		if (len(retries)+1)*100 > pct*len(primaries) {
			return false
		}
		retries = append(retries, now)
		return true
	}
	admission := make(chan struct{}, 24)
	attempt := func(ctx context.Context) bool {
		start := time.Now()
		select {
		case admission <- struct{}{}:
			defer func() { <-admission }()
		default:
			time.Sleep(22 * time.Millisecond)
			return false
		}
		select {
		case workers <- struct{}{}:
		case <-ctx.Done():
			return false
		}
		time.Sleep(12 * time.Millisecond)
		<-workers
		err := cache.Get(ctx, "order:1").Err()
		return err == nil && time.Since(start) <= 22*time.Millisecond
	}
	http.HandleFunc("/api/storm", func(w http.ResponseWriter, r *http.Request) {
		allow(true)
		for k := 0; k <= maxRetries; k++ {
			if k > 0 {
				time.Sleep(time.Millisecond)
				if !allow(false) {
					break
				}
			}
			if attempt(r.Context()) {
				fmt.Fprint(w, "ok")
				return
			}
		}
		w.WriteHeader(503)
	})
	log.Fatal(http.ListenAndServe(":8080", nil))
}
