#!/usr/bin/env bash
# Mide arranque, memoria (RSS/PSS) y CPU en reposo de Poma AI en Linux bajo Xvfb.
# Uso: scripts/measure_linux.sh [ruta_binario]
# Nota: en Windows el WebView es WebView2 (Edge); estas cifras son de WebKitGTK.
set -euo pipefail
BIN="${1:-src-tauri/target/release/poma-ai}"
DISPLAY_NUM=":99"
IDLE_WAIT="${IDLE_WAIT:-20}"
CPU_SAMPLE="${CPU_SAMPLE:-30}"

Xvfb "$DISPLAY_NUM" -screen 0 1600x1000x24 >/dev/null 2>&1 &
XVFB_PID=$!
trap 'kill $APP_PID 2>/dev/null || true; kill $XVFB_PID 2>/dev/null || true' EXIT
sleep 1
export DISPLAY="$DISPLAY_NUM"

START=$(date +%s.%N)
"$BIN" >/tmp/poma-run.log 2>&1 &
APP_PID=$!

# Tiempo hasta que aparece la ventana "Poma AI"
WINDOW_T=""
for _ in $(seq 1 300); do
  if xwininfo -root -tree 2>/dev/null | grep -q '"Poma AI"'; then
    WINDOW_T=$(echo "$(date +%s.%N) - $START" | bc); break
  fi
  sleep 0.02
done

# Tiempo hasta que el WebProcess existe (contenido cargándose)
sleep "$IDLE_WAIT"

pids_tree() {
  local p=$1; echo "$p"
  for c in $(pgrep -P "$p" || true); do pids_tree "$c"; done
}
ALL_PIDS=$(pids_tree "$APP_PID" | sort -u)

echo "== Poma AI — medición Linux (WebKitGTK) =="
echo "Binario: $BIN ($(du -h "$BIN" | cut -f1))"
echo "Tiempo hasta ventana visible: ${WINDOW_T:-no detectado} s"
TOTAL_RSS=0; TOTAL_PSS=0
printf "%-8s %-28s %10s %10s\n" PID PROCESO RSS_MB PSS_MB
for p in $ALL_PIDS; do
  [ -r /proc/$p/status ] || continue
  name=$(cat /proc/$p/comm)
  rss=$(awk '/^VmRSS/{print $2}' /proc/$p/status)
  pss=$(awk '/^Pss:/{print $2}' /proc/$p/smaps_rollup 2>/dev/null || echo 0)
  TOTAL_RSS=$((TOTAL_RSS + rss)); TOTAL_PSS=$((TOTAL_PSS + pss))
  printf "%-8s %-28s %10.1f %10.1f\n" "$p" "$name" "$(echo "$rss/1024" | bc -l)" "$(echo "$pss/1024" | bc -l)"
done
printf "TOTAL RSS: %.1f MB | TOTAL PSS (sin duplicar compartida): %.1f MB\n" \
  "$(echo "$TOTAL_RSS/1024" | bc -l)" "$(echo "$TOTAL_PSS/1024" | bc -l)"

echo "== CPU en reposo (${CPU_SAMPLE}s, pidstat) =="
PID_LIST=$(echo $ALL_PIDS | tr ' ' ',')
pidstat -u -p "$PID_LIST" "$CPU_SAMPLE" 1 | awk '/Average|Media/'
