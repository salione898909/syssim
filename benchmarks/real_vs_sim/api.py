from psycopg_pool import ConnectionPool
import redis

cache = redis.Redis(host="cache")
pool = ConnectionPool("postgresql://postgres:local-bench@db/postgres", min_size=1, max_size=8)
with pool.connection() as conn:
    conn.execute("SELECT pg_advisory_xact_lock(100)")
    conn.execute("CREATE TABLE IF NOT EXISTS orders(id bigserial primary key, sku int)")

def app(env, start):
    sku = int(env["QUERY_STRING"] or "0")
    cached = cache.get(str(sku))
    with pool.connection() as conn:
        if cached is None:
            value = conn.execute("SELECT %s::int", (sku,)).fetchone()[0]
            cache.set(str(sku), value, ex=60)
        conn.execute("INSERT INTO orders(sku) VALUES (%s)", (sku,))
    start("200 OK", [("Content-Type", "application/json")])
    return [b'{"ok":true}']
