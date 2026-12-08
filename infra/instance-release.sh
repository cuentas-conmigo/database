#!/usr/bin/env bash
# Runs on the instance as root (infra/release.sh sends it through SSM). Switches the API to IMAGE in four steps:
#
#   1. Rehearsal: the new image starts against a copy of the database, with the production settings and no
#      payment reconciliation. If it doesn't answer, production is never touched.
#   2. Backup of the real database.
#   3. Switch: the compose file points at IMAGE and the API restarts.
#   4. Check: if the new API doesn't answer, the previous image comes back, and the backup is restored first
#      when the new image already ran migrations (the previous image refuses to start on a newer schema).
#
#   instance-release.sh IMAGE REGION             all four steps
#   instance-release.sh IMAGE REGION rehearse    only step 1
#
# What it prints ends up in public CI logs, so API logs go to a root-only file instead.
set -euo pipefail

IMAGE="$1"
REGION="$2"
MODE="${3:-release}"
REGISTRY="${IMAGE%%/*}"
DIR=/opt/pagacontufoto
COMPOSE="$DIR/docker-compose.yml"
DATA=/var/lib/pagacontufoto
STAMP="$(date -u +%Y%m%d%H%M%S)"
REHEARSAL=pagacontufoto-ensayo
REHEARSAL_DB=cuentas_ensayo
REHEARSAL_PORT=18080

cd "$DIR"
umask 077

in_postgres() { docker compose exec -T postgres "$@"; }
sql() { in_postgres psql -U cuentas -v ON_ERROR_STOP=1 -qAt "$@"; }
latest_migration() { sql -d "$1" -c "select coalesce(max(version), 0) from _sqlx_migrations where success"; }

# Waits up to two minutes for the API on the instance's loopback port to report itself healthy.
answers() {
  local _
  for _ in $(seq 1 60); do
    grep -q '"ok":true' <<<"$(curl -fsS --max-time 3 "http://127.0.0.1:$1/v1/salud" 2>/dev/null || true)" && return 0
    sleep 2
  done
  return 1
}

remove_rehearsal() {
  docker rm -f "$REHEARSAL" >/dev/null 2>&1 || true
  sql -d postgres -c "drop database if exists $REHEARSAL_DB" >/dev/null 2>&1 || true
  rm -f "${rehearsal_env:-}" "${rehearsal_dump:-}"
}

grep -q '^  postgres:' "$COMPOSE" || { echo "The instance still runs SQLite; deploy once with infra/deploy.sh." >&2; exit 1; }
previous="$(sed -n 's/^ *image: \(.*pagacontufoto-api:.*\)$/\1/p' "$COMPOSE" | head -1)"
[ -n "$previous" ] || { echo "No API image in $COMPOSE." >&2; exit 1; }
if [ "$MODE" = release ] && [ "$previous" = "$IMAGE" ]; then
  echo "Already running ${IMAGE##*/}."
  exit 0
fi

echo "== Pull ${IMAGE##*/} (running ${previous##*/})"
aws ecr get-login-password --region "$REGION" | docker login --username AWS --password-stdin "$REGISTRY" >/dev/null 2>&1 ||
  { echo "Could not log in to ECR." >&2; exit 1; }
docker pull --quiet "$IMAGE" >/dev/null

echo "== Rehearsal on a copy of the database"
rehearsal_dump="$(mktemp)"
rehearsal_env="$(mktemp)"
trap remove_rehearsal EXIT
in_postgres pg_dump -U cuentas -d cuentas -Fc >"$rehearsal_dump"
sql -d postgres -c "drop database if exists $REHEARSAL_DB" -c "create database $REHEARSAL_DB owner cuentas" 2>/dev/null
in_postgres pg_restore -U cuentas -d "$REHEARSAL_DB" --no-owner <"$rehearsal_dump"
docker compose config --format json |
  jq -r --arg db "$REHEARSAL_DB" '.services.api.environment
    | .DATABASE_URL |= sub("/cuentas$"; "/" + $db)
    | .PEY_RECONCILE_EVERY = "0"
    | to_entries[] | "\(.key)=\(.value)"' >"$rehearsal_env"
grep -q "^DATABASE_URL=.*/$REHEARSAL_DB\$" "$rehearsal_env" || { echo "Could not point the rehearsal at the copy." >&2; exit 1; }
network="$(docker inspect -f '{{range $name, $_ := .NetworkSettings.Networks}}{{$name}}{{end}}' "$(docker compose ps -q postgres)")"
docker run -d --name "$REHEARSAL" --network "$network" -p "127.0.0.1:$REHEARSAL_PORT:8080" \
  --env-file "$rehearsal_env" "$IMAGE" >/dev/null
if ! answers "$REHEARSAL_PORT"; then
  log="$DATA/release-$STAMP-rehearsal.log"
  docker logs "$REHEARSAL" >"$log" 2>&1 || true
  echo "The new image did not start on the copy, so production is unchanged. Its log: $log" >&2
  exit 1
fi
echo "The new image answers on the copy (migration $(latest_migration "$REHEARSAL_DB"))."
remove_rehearsal
trap - EXIT
[ "$MODE" = release ] || exit 0

backup="$DATA/cuentas-$STAMP.dump"
in_postgres pg_dump -U cuentas -d cuentas -Fc >"$backup"
before="$(latest_migration cuentas)"
echo "== Backup $backup (migration $before)"

echo "== Switch"
cp "$COMPOSE" "$COMPOSE.previous"
sed -i "s#^\( *image: \).*pagacontufoto-api:.*#\1$IMAGE#" "$COMPOSE"
./start.sh >/dev/null
if answers 80; then
  echo "== Live: ${IMAGE##*/} (migration $(latest_migration cuentas))"
  exit 0
fi

log="$DATA/release-$STAMP.log"
docker compose logs api --no-log-prefix >"$log" 2>&1 || true
echo "The new image did not answer after the switch; going back to ${previous##*/}. Its log: $log" >&2
after="$(latest_migration cuentas || echo unknown)"
if [ "$after" != "$before" ]; then
  echo "Migrations ran ($before -> $after), so the backup is restored first." >&2
  docker compose stop api >/dev/null
  in_postgres pg_restore -U cuentas -d cuentas --clean --if-exists --no-owner <"$backup"
fi
cp "$COMPOSE.previous" "$COMPOSE"
./start.sh >/dev/null
if answers 80; then
  echo "Back on ${previous##*/}." >&2
else
  echo "The previous image does not answer either. Check the instance now." >&2
fi
exit 1
