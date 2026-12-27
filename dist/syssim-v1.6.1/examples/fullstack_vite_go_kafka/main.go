package main

import (
    "context"
    "database/sql"
    "log"
    "time"

    "github.com/gofiber/fiber/v2"
    _ "github.com/lib/pq"
    "github.com/redis/go-redis/v9"
    "github.com/segmentio/kafka-go"
)

func main() {
    db, err := sql.Open("postgres", "postgres://postgres@sales/postgres?sslmode=disable")
    if err != nil { log.Fatal(err) }
    cache := redis.NewClient(&redis.Options{Addr:"hot:6379"})
    writer := &kafka.Writer{Addr:kafka.TCP("events:9092"), Topic:"orders", AllowAutoTopicCreation:true, BatchTimeout:time.Millisecond}
    go func() {
        reader := kafka.NewReader(kafka.ReaderConfig{Brokers:[]string{"events:9092"}, Topic:"orders", GroupID:"demo"})
        for {
            if _, err := reader.ReadMessage(context.Background()); err != nil {
                time.Sleep(time.Second)
            }
        }
    }()
    app := fiber.New()
    app.Get("/api/order", func(c *fiber.Ctx) error {
        ctx, cancel := context.WithTimeout(context.Background(), time.Second)
        defer cancel()
        if cache.Incr(ctx,"count").Err()!=nil { return c.SendStatus(503) }
        if _, err := db.ExecContext(ctx,"SELECT 1"); err!=nil { return c.SendStatus(503) }
        if writer.WriteMessages(ctx,kafka.Message{Value:[]byte("demo")})!=nil { return c.SendStatus(503) }
        return c.SendString("ok")
    })
    log.Fatal(app.Listen(":3000"))
}
