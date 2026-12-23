// Run only against an isolated local PostgreSQL instance with trust on loopback.
package main

import (
	"context"
	"database/sql"
	"encoding/json"
	_ "github.com/lib/pq"
	"os"
	"time"
)

func must(err error) {
	if err != nil {
		panic(err)
	}
}
func main() {
	db, e := sql.Open("postgres", "host=127.0.0.1 port=55482 user=postgres dbname=postgres sslmode=disable")
	must(e)
	defer db.Close()
	db.SetMaxOpenConns(1)
	bg := context.Background()
	pid := func() int { var p int; must(db.QueryRow("select pg_backend_pid()").Scan(&p)); return p }
	out := json.NewEncoder(os.Stdout)
	for i := 0; i < 20; i++ {
		for _, mode := range []string{"control", "queued", "running"} {
			before := pid()
			var release *sql.Conn
			if mode == "queued" {
				release, e = db.Conn(bg)
				must(e)
			}
			start := time.Now().UTC()
			ctx, cancel := context.WithTimeout(bg, 15*time.Millisecond)
			q := "select pg_sleep(0.100)"
			if mode == "control" {
				q = "select 1"
			}
			var v any
			err := db.QueryRowContext(ctx, q).Scan(&v)
			elapsed := time.Since(start)
			cancel()
			if mode != "control" && err == nil {
				panic("expected cancellation")
			}
			reason := ""
			if err != nil {
				reason = err.Error()
			}
			if release != nil {
				must(release.Close())
			}
			open := db.Stats().OpenConnections
			t := time.Now()
			after := pid()
			must(out.Encode(map[string]any{"iteration": i, "case": mode, "start": start, "query_us": elapsed.Microseconds(), "next_select_us": time.Since(t).Microseconds(), "before_pid": before, "after_pid": after, "open_after_query": open, "error": reason}))
		}
	}
}
