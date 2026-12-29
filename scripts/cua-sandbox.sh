#!/usr/bin/env bash
# A Ljós app in a headless sandbox, off the user's screen: its own sway with XWayland, its own
# session bus and AT-SPI registry, and cua-driver (https://cua.ai) to drive it from outside the
# way assistive technology would. The user's display and bus are never touched. Linux only.
#
#   cua-sandbox.sh start [<ljos run args>]   (re)launch `ljos run` there
#   cua-sandbox.sh exec <command…>           run any command there (mise run gallery:run <id> …)
#   cua-sandbox.sh call <tool> [<json>]      a cua-driver tool, on the app start launched
#   cua-sandbox.sh env                       print the sandbox's sockets and directories as KEY=VALUE lines
#   cua-sandbox.sh keyboard on|off           give the seat its keyboard, or take it away
#   cua-sandbox.sh stop
#
# start and exec bring up what is not running. call fills in the app's pid, a shared session
# label and foreground delivery where the tool takes them; it holds a button down
# (mouse_button_down, mouse_drag, mouse_button_up) through XTEST, with xdotool, as the app
# does not read the events the driver's own post. Files go under LJOS_CUA_HOME, by default the
# checkout's own directory in the target directory (checkout_dir in mise-tasks/_lib/env.sh).
#
# The compositor is headless, and a headless seat has no keyboard. A compositor gives the
# keyboard focus, and tells a client it has it or has lost it, only on a seat with one, so a
# window there was never active and never stopped being. The sandbox gives its seat a keyboard
# before anything runs: a virtual one that types nothing (scripts/seat-keyboard.py, Python's
# standard library alone). The tools that type (cua-driver, xdotool) go through XWayland's
# XTEST, not through it. `keyboard off` takes it away again, for what an app does on a seat
# without one (a kiosk, a tablet), until `keyboard on` gives it back or the sandbox stops.
#
# The compositor renders in software (pixman), so its clients do too: Mesa's llvmpipe. With
# LJOS_CUA_GPU=<render node> (/dev/dri/renderD128) it renders on that GPU and hands its
# clients buffers there, which measures an app on the hardware it ships on; give that sandbox
# its own LJOS_CUA_HOME.
#
# The screen is LJOS_CUA_RESOLUTION, default 1600x1000; 720x1280 is one an app laid out for a
# phone held upright sees. It is the compositor's, so a sandbox of another size needs its own
# LJOS_CUA_HOME too.
#
# The sandbox tells its bus that something reads accessibility trees, so an app exposes its own
# there. cua-driver tells the bus a screen reader runs, which no bus signal tells apart from one. Apps
# get LJOS_SCREEN_READER=off unless it is set, so they do what they do for a user without one
# (ARCHITECTURE.md section 14); their accessibility tree is exposed all the same.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
# The tasks' target directory, sandbox home and cargo, whether a task runs this or a person
# does: a task's cargo is a shell function, which does not reach this script, and without it a
# linked worktree's build leaves out its main checkout's settings.
# shellcheck source-path=SCRIPTDIR source=../mise-tasks/_lib/env.sh
. "$root/mise-tasks/_lib/env.sh"

die() {
  echo "desktop:cua: $*" >&2
  exit 1
}

target="$CARGO_TARGET_DIR"
home="$LJOS_CUA_HOME"
# Socket paths have a short length limit: they go in the user's runtime dir, keyed by home.
runtime="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
[[ -d $runtime ]] || die "no XDG_RUNTIME_DIR for the sandbox's sockets"
run="$runtime/ljos-cua-$(printf %s "$home" | cksum | cut -d' ' -f1)"
session=ljos

# A pid is recorded with its start time, so a stale file never names another process.
track() { echo "$1 $(sed 's/.*) //' "/proc/$1/stat" | cut -d' ' -f20)" > "$home/$2.pid"; }
pid_of() {
  local pid start
  read -r pid start 2> /dev/null < "$home/$1.pid" || return 1
  [[ $(sed 's/.*) //' "/proc/$pid/stat" 2> /dev/null | cut -d' ' -f20) == "$start" ]] && echo "$pid"
}
stop_one() {
  local pid alive
  if pid=$(pid_of "$1"); then
    # A setsid'd process leads its own group; take what it started with it.
    if kill -- "-$pid" 2> /dev/null; then
      alive=(kill -0 -- "-$pid")
    else
      kill "$pid"
      alive=(pid_of "$1")
    fi
    for _ in $(seq 100); do
      "${alive[@]}" > /dev/null 2>&1 || break
      sleep 0.1
    done
  fi
  rm -f "$home/$1.pid"
}

# wait_for <seconds> <what> <command...>: until the command succeeds.
wait_for() {
  local deadline=$((SECONDS + $1)) what=$2
  shift 2
  until "$@"; do
    ((SECONDS < deadline)) || die "timed out waiting for $what"
    sleep 0.2
  done
}

user_config="${XDG_CONFIG_HOME:-$HOME/.config}"
user_data="${XDG_DATA_HOME:-$HOME/.local/share}"
user_state="${XDG_STATE_HOME:-$HOME/.local/state}"

# What a driven app saves (Settings, LocalStorage) stays in the sandbox: in the user's own
# directories it would outlive the run and change what the next run or render shows. HOME
# moves too, so a variable left relative or empty falls back inside the sandbox, and Ljós is
# told the real home (LJOS_GUARD_HOME), which it then refuses to write in. The
# user's fonts and font configuration come along, so text looks as it does outside.
own_dirs() {
  local xdg="$home/xdg"
  mkdir -p "$xdg/config" "$xdg/data" "$xdg/state" "$xdg/cache" "$xdg/home"
  if [[ -d $user_config/fontconfig ]]; then ln -sfn "$user_config/fontconfig" "$xdg/config/fontconfig"; fi
  if [[ -d $user_data/fonts ]]; then ln -sfn "$user_data/fonts" "$xdg/data/fonts"; fi
  # The user's own folders stay out too: an app that opens the pictures folder (photosurface)
  # would otherwise load every photo the user has, and show something else on each machine.
  local dir
  : > "$xdg/config/user-dirs.dirs"
  for dir in DESKTOP DOCUMENTS DOWNLOAD MUSIC PICTURES VIDEOS PUBLICSHARE TEMPLATES; do
    mkdir -p "$xdg/user/${dir,,}"
    echo "XDG_${dir}_DIR=\"$xdg/user/${dir,,}\"" >> "$xdg/config/user-dirs.dirs"
  done
}

sandbox_env=()
load_sandbox() {
  [[ -s $home/display && -s $home/bus ]] || die "the sandbox is not running: mise run desktop:cua"
  own_dirs
  # mise's own directories follow XDG unless pinned, and a command run there needs its tools
  # and trusted configs.
  sandbox_env=(env -u WAYLAND_DISPLAY -u SWAYSOCK -u AT_SPI_BUS_ADDRESS -u HYPRLAND_INSTANCE_SIGNATURE
    DISPLAY="$(< "$home/display")" XDG_RUNTIME_DIR="$run" DBUS_SESSION_BUS_ADDRESS="$(< "$home/bus")"
    XDG_CONFIG_HOME="$home/xdg/config" XDG_DATA_HOME="$home/xdg/data" XDG_STATE_HOME="$home/xdg/state"
    XDG_CACHE_HOME="$home/xdg/cache" HOME="$home/xdg/home" LJOS_GUARD_HOME="${LJOS_GUARD_HOME:-$HOME}"
    CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
    MISE_CONFIG_DIR="${MISE_CONFIG_DIR:-$user_config/mise}" MISE_DATA_DIR="${MISE_DATA_DIR:-$user_data/mise}"
    MISE_STATE_DIR="${MISE_STATE_DIR:-$user_state/mise}"
    CUA_DRIVER_RS_HOME="$home/cua" CUA_DRIVER_RS_TELEMETRY_ENABLED=0 CUA_DRIVER_RS_UPDATE_CHECK=0
    LJOS_SCREEN_READER="${LJOS_SCREEN_READER:-off}")
}

start_sway() {
  if pid_of sway > /dev/null; then
    load_sandbox
    return
  fi
  command -v sway > /dev/null || die "needs sway, with Xwayland, for the headless display"
  command -v dbus-run-session > /dev/null || die "needs dbus-run-session (dbus)"
  # What ran on a previous sandbox's display and bus goes with it.
  stop_one app
  stop_one cua
  stop_one registry
  stop_one keyboard
  mkdir -p "$run" && chmod 700 "$run"
  # A new sandbox's seat has its keyboard, whatever the last one was told.
  rm -f "$home/display" "$home/wayland" "$home/bus" "$home/sway.raw" "$home/keyboard.off"
  # The stock session bus listens in /tmp; this one's socket goes with the sandbox's others.
  cat > "$home/bus.config" << EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <keep_umask/>
  <listen>unix:dir=$run</listen>
  <auth>EXTERNAL</auth>
  <standard_session_servicedirs/>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF
  cat > "$home/sway.config" << EOF
output HEADLESS-1 resolution ${LJOS_CUA_RESOLUTION:-1600x1000}
default_border none
# Windows keep the size they ask for, as on a desktop that does not tile.
for_window [all] floating enable
xwayland enable
exec printenv WAYLAND_DISPLAY > "$home/wayland"
exec printenv DISPLAY > "$home/display"
EOF
  local renderer=(WLR_RENDERER=pixman)
  if [[ -n ${LJOS_CUA_GPU:-} ]]; then
    [[ -c $LJOS_CUA_GPU ]] || die "LJOS_CUA_GPU=$LJOS_CUA_GPU is not a render node"
    renderer=(WLR_RENDERER=gles2 WLR_RENDER_DRM_DEVICE="$LJOS_CUA_GPU")
  fi
  # shellcheck disable=SC2016 # expanded by the sandbox's shell
  (cd "$home" && exec env -u WAYLAND_DISPLAY -u DISPLAY -u SWAYSOCK -u DBUS_SESSION_BUS_ADDRESS \
    XDG_RUNTIME_DIR="$run" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 "${renderer[@]}" \
    setsid dbus-run-session --config-file="$home/bus.config" -- sh -c 'echo "$DBUS_SESSION_BUS_ADDRESS" > bus; echo $$ > sway.raw; exec sway -c sway.config' \
    > "$home/sway.log" 2>&1) &
  wait_for 20 "sway (see $home/sway.log)" test -s "$home/sway.raw"
  track "$(< "$home/sway.raw")" sway
  wait_for 20 "Xwayland (see $home/sway.log; mise run desktop:cua:stop cleans up)" test -s "$home/display"
  load_sandbox
}

# The compositor's Wayland and IPC sockets, in $wayland and $sock. A sway that died leaves its
# sockets behind, so both are the running sway's: the Wayland one by the name it gave its
# clients, the IPC one by its pid, which sway names it after.
sockets() {
  local pid
  pid=$(pid_of sway) || die "the sandbox is not running: mise run desktop:cua"
  if [[ -s $home/wayland ]]; then
    wayland="$run/$(< "$home/wayland")"
  else
    # A sandbox started before sway wrote its socket's name down.
    for wayland in "$run"/wayland-*; do
      [[ -S $wayland ]] && break
    done
  fi
  sock="$run/sway-ipc.$(id -u).$pid.sock"
  [[ -S $wayland && -S $sock ]] || die "the sandbox's sway has no sockets in $run"
}

# The seat has a keyboard: bit 2 of its capabilities (wl_seat's capability enum). 0 it has,
# 1 it has none, 2 sway did not say, which is neither.
seat_has_keyboard() {
  local wayland sock seats caps
  sockets
  seats=$(swaymsg -s "$sock" -t get_seats -r) || return 2
  caps=$(sed -n '/"capabilities": *[0-9]/{s/.*"capabilities": *\([0-9]*\).*/\1/p;q;}' <<< "$seats")
  [[ $caps =~ ^[0-9]+$ ]] || return 2
  (((caps & 2) != 0))
}
seat_has_no_keyboard() {
  local status=0
  seat_has_keyboard || status=$?
  ((status == 1))
}
keyboard_up() {
  pid_of keyboard > /dev/null || die "the seat's keyboard ended: $(< "$home/keyboard.log")"
  seat_has_keyboard
}

start_keyboard() {
  # Taken away (keyboard off), it stays away when start, exec or call bring the rest up.
  [[ -e $home/keyboard.off ]] && return
  if ! pid_of keyboard > /dev/null; then
    local wayland sock
    sockets
    # The client finds the compositor by its socket, as any Wayland client does; the sandbox's
    # environment leaves Wayland out for the X11 apps it starts.
    "${sandbox_env[@]}" WAYLAND_DISPLAY="$wayland" setsid python3 -I "$root/scripts/seat-keyboard.py" \
      > "$home/keyboard.log" 2>&1 < /dev/null &
    track $! keyboard
  fi
  # A helper still running from an earlier start may not have reached the seat yet, so the
  # seat is asked either way; one that never does is stopped, and the next start replaces it.
  local deadline=$((SECONDS + 20))
  until keyboard_up; do
    if ((SECONDS >= deadline)); then
      stop_one keyboard
      die "timed out waiting for the seat's keyboard (see $home/keyboard.log)"
    fi
    sleep 0.2
  done
}

keyboard() {
  case ${1:-} in
    on)
      rm -f "$home/keyboard.off"
      up
      ;;
    off)
      pid_of sway > /dev/null || die "the sandbox is not running: mise run desktop:cua"
      : > "$home/keyboard.off"
      stop_one keyboard
      wait_for 20 "the seat to lose its keyboard" seat_has_no_keyboard
      ;;
    *) die "usage: cua-sandbox.sh keyboard on|off" ;;
  esac
}

start_registry() {
  pid_of registry > /dev/null && return
  local bin
  for bin in /usr/lib/at-spi2-registryd /usr/libexec/at-spi2-registryd /usr/lib/at-spi2-core/at-spi2-registryd /usr/lib/*/at-spi2-registryd; do
    [[ -x $bin ]] && break
  done
  [[ -x $bin ]] || die "needs at-spi2-core (at-spi2-registryd) for the accessibility tree"
  # Its D-Bus activation goes through systemd, which the private bus cannot reach.
  "${sandbox_env[@]}" setsid "$bin" --use-gnome-session=false > "$home/registry.log" 2>&1 &
  track $! registry
  # cua-driver looks for the registry once, as it starts, and an app joins the accessibility bus
  # only while the session bus says that something reads its tree (IsEnabled of org.a11y.Status).
  # A driver that was up before the registry never said so, and no app of that sandbox joined
  # (features/tooling/desktop-sandbox-accessibility.feature). So the registry is waited for, and
  # the sandbox says it itself, with cua-driver or without.
  wait_for 20 "the AT-SPI registry (see $home/registry.log)" registry_up
  "${sandbox_env[@]}" dbus-send --session --print-reply --dest=org.a11y.Bus /org/a11y/bus \
    org.freedesktop.DBus.Properties.Set string:org.a11y.Status string:IsEnabled variant:boolean:true \
    >> "$home/registry.log" 2>&1 || die "the session bus takes no reader of accessibility trees (see $home/registry.log)"
}

# Whether the registry owns its name on the accessibility bus.
registry_up() {
  local bus owned
  pid_of registry > /dev/null || die "the AT-SPI registry ended: $(< "$home/registry.log")"
  bus=$("${sandbox_env[@]}" dbus-send --session --print-reply=literal --dest=org.a11y.Bus \
    /org/a11y/bus org.a11y.Bus.GetAddress 2> /dev/null) || return 1
  owned=$("${sandbox_env[@]}" dbus-send --bus="${bus//[[:space:]]/}" --print-reply=literal \
    --dest=org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus.NameHasOwner \
    string:org.a11y.atspi.Registry 2> /dev/null) || return 1
  [[ $owned == *'boolean true'* ]]
}

# A login session starts its settings portal (systemd's xdg-desktop-portal.service) before any
# application runs. Left to the sandbox's bus, it started on the first app's question and took
# seconds looking for backends the sandbox has none of, so the answer came after the app looked
# at rest and woke the threads that hear the bus while a scenario counted a still window's
# wakes (features/tooling/desktop-sandbox-portal.feature). The bus answers once the portal owns
# its name, and at once when it already runs; a machine without the portal answers that it
# knows no such service, and apps then read no desktop settings, as they would there.
start_portal() {
  "${sandbox_env[@]}" dbus-send --session --print-reply --reply-timeout=30000 \
    --dest=org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus.StartServiceByName \
    string:org.freedesktop.portal.Desktop uint32:0 > "$home/portal.log" 2>&1 || true
}

start_cua() {
  pid_of cua > /dev/null && return
  # cua-driver is optional: without it the sandbox still keeps windows off the user's screen,
  # and the app's own inspector (--mcp) drives it.
  command -v cua-driver > /dev/null || return 0
  rm -f "$run/cua.sock"
  "${sandbox_env[@]}" setsid cua-driver serve --socket "$run/cua.sock" > "$home/cua.log" 2>&1 &
  track $! cua
  wait_for 20 "cua-driver (see $home/cua.log)" test -S "$run/cua.sock"
  # Its agent cursor is a window over the whole screen; hidden now, before any app runs (see call).
  "${sandbox_env[@]}" cua-driver call --socket "$run/cua.sock" set_agent_cursor_enabled \
    "{\"session\":\"$session\",\"enabled\":false}" > /dev/null
}

up() {
  [[ $(uname -s) == Linux ]] || die "runs on Linux only"
  command -v python3 > /dev/null || die "needs python3 to give the seat a keyboard (scripts/seat-keyboard.py): install python"
  mkdir -p "$home"
  start_sway
  start_keyboard
  start_registry
  start_portal
  start_cua
}

app_window() {
  local pid windows
  pid=$(pid_of app) || die "the app quit; see $home/app.log"
  pid_of cua > /dev/null || return 0
  windows=$("${sandbox_env[@]}" cua-driver call --socket "$run/cua.sock" list_windows "{\"session\":\"$session\"}" 2> /dev/null) || return 1
  grep -qE "\"pid\": *${pid}[^0-9]" <<< "$windows"
}
start() {
  (($#)) || die "usage: mise run desktop:cua <file.qml> [<ljos run args>]"
  up
  stop_one app
  # The app runs the sandbox's own link to the ljos it built (pin_programs): another checkout
  # may build into the same target while the app is driven.
  # LJOS_CLI_CARGO_FEATURES picks optional features of `ljos`, as `webengine`,
  # whose helper is pinned beside it.
  local features=() programs ljos cef runtime=()
  if [ -n "${LJOS_CLI_CARGO_FEATURES:-}" ]; then
    features=(--features "$LJOS_CLI_CARGO_FEATURES")
    case ",$LJOS_CLI_CARGO_FEATURES," in
      *,webengine,*)
        export CEF_PATH="${CEF_PATH:-$target/cef}"
        pin_programs "$home/bin" build --quiet --manifest-path "$root/Cargo.toml" -p ljos_webengine --features cef \
          --bin ljos-webengine-helper > /dev/null || die "ljos-webengine-helper did not build"
        ;;
    esac
  fi
  programs="$(pin_programs "$home/bin" build --quiet --manifest-path "$root/Cargo.toml" -p ljos_cli \
    ${features[@]+"${features[@]}"})" || die "ljos did not build"
  ljos="$(pinned_program ljos "$programs")"
  [ -n "$ljos" ] || die "the build made no ljos"
  case ",${LJOS_CLI_CARGO_FEATURES:-}," in
    *,webengine,*)
      # The cef crate's build script copies CEF's runtime into the build directory's profile
      # directory, not beside the pinned programs, so the app is told where it is. After both
      # builds, as either may have copied it, unstripped (see the script).
      cef="$(build_dir)/debug" || die "cargo did not say where CEF's runtime is"
      "$root/scripts/strip-cef-runtime.sh" "$cef"
      runtime=(LD_LIBRARY_PATH="$cef${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" LJOS_CEF_DIR="$cef")
      ;;
  esac
  # X11 through XWayland: cua-driver's input and capture are X11's.
  "${sandbox_env[@]}" ${runtime[@]+"${runtime[@]}"} setsid "$ljos" run "$@" > "$home/app.log" 2>&1 &
  track $! app
  wait_for 60 "the app's window (see $home/app.log)" app_window
  cat << EOF
ljos run (pid $(pid_of app)) is up in the sandbox; its output is in $home/app.log.
$(command -v cua-driver > /dev/null && echo "  mise run desktop:cua:call get_window_state '{\"screenshot_out_file\":\"$home/shot.png\"}'")
mise run desktop:cua:stop ends it.
EOF
}

exec_in() {
  (($#)) || die "usage: mise run desktop:cua:exec <command…>"
  up
  exec "${sandbox_env[@]}" "$@"
}

# What a program outside the sandbox needs to reach it: the compositor's Wayland and IPC
# sockets, the X display and the bus, and the directories its applications save into. `mise run bench` starts its applications from the
# user's session (systemd-run needs the user's service manager) and hands them these.
print_env() {
  up
  local wayland sock
  sockets
  printf '%s\n' "WAYLAND_DISPLAY=$wayland" "SWAYSOCK=$sock" "DISPLAY=$(< "$home/display")" \
    "DBUS_SESSION_BUS_ADDRESS=$(< "$home/bus")" "XDG_RUNTIME_DIR=$run" \
    "XDG_CONFIG_HOME=$home/xdg/config" "XDG_DATA_HOME=$home/xdg/data" "XDG_STATE_HOME=$home/xdg/state" \
    "XDG_CACHE_HOME=$home/xdg/cache" "HOME=$home/xdg/home" "LJOS_GUARD_HOME=${LJOS_GUARD_HOME:-$HOME}" \
    "LJOS_SCREEN_READER=${LJOS_SCREEN_READER:-off}" "LJOS_CUA_HOME=$home"
}

# Adds "key":value to the json object unless it has the key or the tool does not take it.
with() {
  [[ $json == *"\"$1\""* || $schema != *"\"$1\""* ]] && return
  if [[ $json =~ ^[[:space:]]*\{[[:space:]]*\}[[:space:]]*$ ]]; then
    json="{\"$1\":$2}"
  else
    json="{\"$1\":$2,${json#*\{}"
  fi
}
# Foreground input waits for its window to be the focused one, and cua-driver cannot take
# focus from another XWayland window under sway: with two apps up (an app and an observer of
# it), input for the one without focus was refused. The compositor is the sandbox's own, so
# it is asked to focus the window the call names, by X11 id, else by pid.
focus_target() {
  [[ $json == *'"delivery_mode"'*'"foreground"'* ]] || return 0
  local criteria
  if [[ $json =~ \"window_id\"[[:space:]]*:[[:space:]]*([0-9]+) ]]; then
    criteria="id=${BASH_REMATCH[1]}"
  elif [[ $json =~ \"pid\"[[:space:]]*:[[:space:]]*([0-9]+) ]]; then
    criteria="pid=${BASH_REMATCH[1]}"
  else
    return 0
  fi
  focus "$criteria"
}
focus() {
  local pid sock
  # The running sway's socket, by its pid as in sockets(): a dead sway's would take the
  # command and focus nothing. Without one there is nothing to focus, which is not an error.
  pid=$(pid_of sway) || return 0
  sock="$run/sway-ipc.$(id -u).$pid.sock"
  [[ -S $sock ]] || return 0
  swaymsg -s "$sock" "[$1] focus" > /dev/null 2>&1 || true
}

# A number or a string the json has under a key; fails when it has none.
json_num() { [[ $json =~ \"$1\"[[:space:]]*:[[:space:]]*(-?[0-9]+(\.[0-9]+)?) ]] && printf '%.0f' "${BASH_REMATCH[1]}"; }
json_str() { [[ $json =~ \"$1\"[[:space:]]*:[[:space:]]*\"([^\"]*)\" ]] && echo "${BASH_REMATCH[1]}"; }

# cua-driver's held-button tools post core X11 events with XSendEvent. The app reads the
# pointer through XInput2 (winit), which never sees those: a press held with them, a long
# press or a drag, did nothing. In the sandbox they go through XTEST, as cua-driver's own
# foreground click and drag do, so the app sees what a user's pointer does. The button held
# is kept in $home/held between calls. Coordinates are window-local, as the driver's are.
held() {
  command -v xdotool > /dev/null ||
    die "$tool needs xdotool: cua-driver's own posts events the app does not read (use drag, from == to with duration_ms, for a long press)"
  [[ $(json_str coordinate_frame) != desktop ]] || die "$tool: only window coordinates in the sandbox"
  local state=$home/held win x y button=1 hx hy steps ms i
  if [[ $tool == mouse_button_down ]]; then
    win=$(json_num window_id) || die "$tool needs window_id"
    case $(json_str button) in right) button=3 ;; middle) button=2 ;; esac
  else
    read -r win hx hy button 2> /dev/null < "$state" || die "$tool: no button is held (mouse_button_down)"
  fi
  x=$(json_num x) || x=${hx:-}
  y=$(json_num y) || y=${hy:-}
  [[ -n $x && -n $y ]] || die "$tool needs x and y"
  focus "id=$win"
  xdo() { "${sandbox_env[@]}" xdotool "$@"; }
  case $tool in
    mouse_button_down)
      xdo mousemove --window "$win" "$x" "$y" mousedown "$button"
      echo "$win $x $y $button" > "$state"
      ;;
    mouse_drag)
      steps=$(json_num steps) || steps=20
      ms=$(json_num duration_ms) || ms=500
      ((steps > 0)) || steps=1
      for ((i = 1; i <= steps; i++)); do
        sleep "$(printf '%d.%03d' $((ms / steps / 1000)) $((ms / steps % 1000)))"
        xdo mousemove --window "$win" $((hx + (x - hx) * i / steps)) $((hy + (y - hy) * i / steps))
      done
      echo "$win $x $y $button" > "$state"
      ;;
    mouse_button_up)
      xdo mousemove --window "$win" "$x" "$y" mouseup "$button"
      rm -f "$state"
      ;;
  esac
  printf '{"route":"xtest","summary":"%s button %s at (%s, %s) of window %s through XTEST"}\n' \
    "$tool" "$button" "$x" "$y" "$win"
}
# On a fresh display the first press a pointer tool made reached the app at the point the
# pointer sat on, not the one asked for: the app had not yet seen the pointer come in, and a
# press only says which button went down (winit), so it is taken where the pointer was last
# seen. The pointer goes to the tool's point first, through XTEST, so the app sees it arrive.
point_first() {
  command -v xdotool > /dev/null || return 0
  [[ $(json_str coordinate_frame) != desktop ]] || return 0
  local win x y
  win=$(json_num window_id) || return 0
  x=$(json_num x) || x=$(json_num from_x) || return 0
  y=$(json_num y) || y=$(json_num from_y) || return 0
  "${sandbox_env[@]}" xdotool mousemove --window "$win" "$x" "$y" 2> /dev/null || true
}

call() {
  (($#)) || die "usage: mise run desktop:cua:call <tool> [<json>]   (cua-driver list-tools names them)"
  pid_of cua > /dev/null || die "cua-driver is not running in the sandbox: mise run desktop:cua (needs cua-driver on the PATH)"
  load_sandbox
  local tool=$1 app
  json=${2:-'{}'}
  case $tool in
    mouse_button_down | mouse_drag | mouse_button_up)
      held
      return
      ;;
  esac
  schema=$(cua-driver describe "$tool") || exit
  # Screenshot-relative coordinates need the session the screenshot was taken in.
  with session "\"$session\""
  app=$(pid_of app) && with pid "$app"
  with delivery_mode '"foreground"'
  focus_target
  point_first
  # A pointer tool shows the agent cursor again. Its overlay lets clicks through, and hiding it
  # here would unmap a window: X11 hands the focus away and back, and an app closes its popups
  # on losing it, so a popup a click opened would be gone by the screenshot after it.
  # The driver ends an idle session and then refuses its name; starting it again is a no-op
  # while it lives.
  "${sandbox_env[@]}" cua-driver call --socket "$run/cua.sock" start_session \
    "{\"session\":\"$session\"}" > /dev/null
  exec "${sandbox_env[@]}" cua-driver call --socket "$run/cua.sock" "$tool" "$json"
}

# What the sandbox's bus started on demand (the document portal, gvfs) leaves its own process
# group and mounts a FUSE file system in the runtime directory; it outlives the bus and keeps
# that directory from being removed. Only processes whose runtime directory is this sandbox's.
stop_activated() {
  local env pid mount
  for env in /proc/[0-9]*/environ; do
    pid=${env#/proc/}
    pid=${pid%/environ}
    [[ $pid == "$$" || $pid == "$PPID" ]] && continue
    [[ -O $env ]] || continue
    grep -qxF "XDG_RUNTIME_DIR=$run" <<< "$(tr '\0' '\n' 2> /dev/null < "$env")" && kill "$pid" 2> /dev/null
  done
  while read -r _ mount _; do
    [[ $mount == "$run"/* ]] || continue
    fusermount3 -uz "$mount" 2> /dev/null || fusermount -uz "$mount" 2> /dev/null || true
  done < /proc/mounts
}

stop() {
  for part in app cua registry keyboard sway; do stop_one "$part"; done
  [[ -d $run ]] && stop_activated
  rm -f "$home/display" "$home/bus" "$home/keyboard.off"
  rm -rf "$run"
}

case ${1:-} in
  start | call | keyboard | stop)
    verb=$1
    shift
    "$verb" "$@"
    ;;
  exec)
    shift
    exec_in "$@"
    ;;
  env) print_env ;;
  *) die "usage: cua-sandbox.sh start|exec|call|env|keyboard|stop" ;;
esac
