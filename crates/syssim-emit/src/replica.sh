set -eu
export PGPASSWORD="$POSTGRES_PASSWORD"
if [ ! -s "$PGDATA/PG_VERSION" ]; then
    mkdir -p "$PGDATA"
    chown postgres:postgres "$PGDATA"
    chmod 700 "$PGDATA"
    until pg_isready -h "$PRIMARY_HOST" -U postgres; do sleep 2; done
    gosu postgres pg_basebackup -h "$PRIMARY_HOST" -U postgres -D "$PGDATA" -R -X stream -w
fi
exec docker-entrypoint.sh postgres -c hot_standby=on -c max_wal_senders="$WAL_SENDERS" -c max_connections="$POOL_MAX"
