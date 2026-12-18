#!/usr/bin/env bash
# Starts a throw-away Radicale on 127.0.0.1:5232 seeded with the dayflow-ical
# fixtures, for crates/dayflow-caldav/tests/radicale.rs (OPS-1).
#
#   scripts/radicale-test.sh start   # default; prints the env var to export
#   scripts/radicale-test.sh stop
#
# Needs python3 + curl. Radicale is installed into a venv under the work dir
# unless `radicale` is already on PATH.
set -euo pipefail

RADICALE_VERSION="3.9.3"
PORT="${RADICALE_PORT:-5232}"
WORK="${RADICALE_WORK:-${TMPDIR:-/tmp}/dayflow-radicale}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FIX="$ROOT/crates/dayflow-ical/tests/fixtures"
BASE="http://127.0.0.1:$PORT"
AUTH="test:test"

stop() {
  if [[ -f "$WORK/pid" ]]; then
    kill "$(cat "$WORK/pid")" 2>/dev/null || true
    rm -f "$WORK/pid"
  fi
}

mkcal() { # name displayname color components
  local color=""
  [[ -n "$3" ]] && color="<I:calendar-color xmlns:I=\"http://apple.com/ns/ical/\">$3</I:calendar-color>"
  curl -fsS -u "$AUTH" -X MKCALENDAR "$BASE/test/$1/" \
    -H 'Content-Type: application/xml' --data-binary "<?xml version=\"1.0\"?>
<C:mkcalendar xmlns:D=\"DAV:\" xmlns:C=\"urn:ietf:params:xml:ns:caldav\"><D:set><D:prop>
<D:displayname>$2</D:displayname>$color
<C:supported-calendar-component-set>$4</C:supported-calendar-component-set>
</D:prop></D:set></C:mkcalendar>" >/dev/null
}

put() { # calendar fixture [unique-uid]
  # Several fixtures share one UID and Radicale rejects duplicates inside a
  # collection, so those are uploaded with a rewritten UID line (all else intact).
  local file="$FIX/$2"
  if [[ -n "${3:-}" ]]; then
    file="$WORK/$2"
    sed "s/^UID:.*/UID:$3/" "$FIX/$2" > "$file"
  fi
  curl -fsS -u "$AUTH" -X PUT "$BASE/test/$1/$2" \
    -H 'Content-Type: text/calendar; charset=utf-8' --data-binary "@$file" >/dev/null
}

# Rights: the owner `test` may write everywhere except in the `readonly`
# calendar, which backs the "403 is not an auth failure" test. The user `seed`
# (not used by the tests) fills it, since Radicale reads this file only at start.
write_rights() {
  {
    printf '[seed]\nuser: seed\ncollection: test(/.*)?\npermissions: RrWw\n\n'
    printf '[root]\nuser: .+\ncollection:\npermissions: R\n\n'
    printf '[principal]\nuser: .+\ncollection: {user}\npermissions: RW\n\n'
    printf '[readonly]\nuser: .+\ncollection: {user}/readonly\npermissions: r\n\n'
    printf '[calendars]\nuser: .+\ncollection: {user}/[^/]+\npermissions: rw\n'
  } > "$WORK/rights"
}

start() {
  stop
  rm -rf "$WORK"; mkdir -p "$WORK/data"
  printf "test:test\nseed:seed\n" > "$WORK/users"
  write_rights
  local bin="radicale"
  if ! command -v radicale >/dev/null; then
    python3 -m venv "$WORK/venv"
    "$WORK/venv/bin/pip" install -q "radicale==$RADICALE_VERSION"
    bin="$WORK/venv/bin/radicale"
  fi
  "$bin" --server-hosts "127.0.0.1:$PORT" \
    --storage-filesystem-folder "$WORK/data" \
    --auth-type htpasswd --auth-htpasswd-filename "$WORK/users" \
    --auth-htpasswd-encryption plain \
    --rights-type from_file --rights-file "$WORK/rights" >"$WORK/radicale.log" 2>&1 &
  echo $! > "$WORK/pid"
  for _ in $(seq 50); do
    curl -s -o /dev/null -u "$AUTH" "$BASE/" && break
    sleep 0.2
  done

  mkcal work "Work" "#0969DAFF" '<C:comp name="VEVENT"/>'
  mkcal personal "Personal" "#1A7F37FF" '<C:comp name="VEVENT"/><C:comp name="VTODO"/>'
  mkcal todos "Todos" "" '<C:comp name="VTODO"/>'
  mkcal scratch "Scratch" "" '<C:comp name="VEVENT"/>'
  put todos todo-timed.ics
  put todos todo-allday.ics
  put todos todo-done.ics
  put todos todo-undated.ics
  put todos todo-recurring.ics
  put work apple-recurring.ics
  put work apple-simple.ics
  put work all-day.ics aaaaaaaa-0000-4000-8000-000000000001
  put personal floating.ics aaaaaaaa-0000-4000-8000-000000000002
  put personal duration.ics aaaaaaaa-0000-4000-8000-000000000003
  AUTH="seed:seed" mkcal readonly "Read only" "" '<C:comp name="VEVENT"/>'
  AUTH="seed:seed" put readonly apple-simple.ics aaaaaaaa-0000-4000-8000-000000000004
  echo "export DAYFLOW_TEST_RADICALE_URL=$BASE/"
}

case "${1:-start}" in
  start) start ;;
  stop) stop ;;
  *) echo "usage: $0 [start|stop]" >&2; exit 2 ;;
esac
