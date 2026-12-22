set -eu
# The official entrypoint sources this hook once, after initdb.
cat >/docker-entrypoint-initdb.d/10-replication.sh <<'INIT'
echo 'host replication postgres all scram-sha-256' >> "$PGDATA/pg_hba.conf"
INIT
exec docker-entrypoint.sh postgres -c wal_level=replica -c max_wal_senders="$WAL_SENDERS" -c max_connections="$POOL_MAX"
