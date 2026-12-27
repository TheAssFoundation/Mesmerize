#!/bin/bash
# Part of Mesmerize. GPL-3.0-or-later. Written with AI assistance (Claude).
# Puts mesmerize-step around the calls of arch-update (https://github.com/Antiz96/arch-update) that can stay silent.
# arch-update reads this file instead of its own common.sh, which is read here first. Everything after it comes from
# upstream's folder again, so nothing of arch-update is copied and a new version of it brings its own parts.
# A call that is not known here runs exactly as upstream wrote it.
# shellcheck disable=SC2154
source "${mz_lib}/common.sh"
libdir=${mz_lib}
_name="Mesmerize Update" # what messages and notifications call it; files and services keep their names

mz_here=$(dirname "${BASH_SOURCE[0]}")
mz_step=${MESMERIZE_STEP:-/usr/bin/mesmerize-step}
mz_root=${MESMERIZE_UPDATE_ROOT:-${mz_here}/system-upgrade}

mz_wrap() {
	exec {mz_ui}>&1     # where steps are shown, also from inside $(...)
	MESMERIZE_STEP_LOG=$("${mz_step}" --new-log update) || return 0
	export MESMERIZE_STEP_LOG
	mz_verbose=()
	[ "${MESMERIZE_VERBOSE}" = 1 ] && mz_verbose=(--verbose)

	# Output that upstream reads: the step is shown on the terminal, the output goes where it always went.
	mz_read() { "${mz_step}" --capture "$@" 2>&"${mz_ui}"; }

	timeout() {
		local foreground="" limit
		[ "${1}" = --foreground ] && { foreground=1; shift; }
		limit=${1}; shift
		case "${1##*/} $*" in
			checkupdates\ *) mz_read --limit "${limit}" --usual 10 --ok 2 --on-limit "going on without it" "Checking for updates" -- "$@" ;;
			paru\ *-Qua*|yay\ *-Qua*|pikaur\ *-Qua*) mz_read --limit "${limit}" --usual 10 --ok 1 --on-limit "going on without them" "Checking for AUR updates" -- \
				bash -c '"${@:2}" 2> "$1"; s=$?; cat "$1" >&2; exit $s' _ "${mz_stamp}.said" "$@" ;; # upstream throws away what it says
			flatpak\ *) mz_read --limit "${limit}" --usual 10 --on-limit "going on without them" "Checking for app updates" -- "$@" ;;
			*) command timeout ${foreground:+--foreground} "${limit}" "$@" ;;
		esac
	}
	curl() { mz_read --usual 5 --after 0.5 "Reading the Arch news" -- curl "$@"; }
	flatpak() {
		case "${1} ${2}" in
			"update ") "${mz_step}" --usual 120 "${mz_verbose[@]}" "Updating the apps" -- flatpak update ;;
			"remote-ls "*) mz_read --usual 10 --after 0.5 "Reading the list of app updates" -- flatpak "$@" ;;
			*) command flatpak "$@" ;;
		esac
	}
	paccache() { mz_read --usual 10 --after 0.5 --ok 1 "Looking for old package files" -- paccache "$@"; }
	pacdiff() { mz_read --usual 10 --after 0.5 "Looking for changed settings files" -- pacdiff "$@"; }
	mz_aur() {
		case " $* " in
			*" -Sua "*) "${mz_step}" --stages build --usual 15 "${mz_verbose[@]}" "Looking at the AUR updates" -- "$@" ;;
			*) command "$@" ;;
		esac
	}
	# Only for a helper that is installed: upstream looks for them by name and would find an empty shell.
	[ -z "$(type -P paru)" ] || paru() { mz_aur paru "$@"; }
	[ -z "$(type -P yay)" ] || yay() { mz_aur yay "$@"; }
	[ -z "$(type -P pikaur)" ] || pikaur() { mz_aur pikaur "$@"; }

	# The commands that need root. sudo asks for the password before the step starts, on the bare terminal.
	mz_su() {
		case "${1} $*" in
			pacman\ *-Syu*) shift; "${mz_su_cmd}" "${mz_root}" "${mz_verbose[@]}" ${MESMERIZE_MIRRORS:+--mirrors} "$@" ;;
			pacman\ *) "${mz_su_cmd}" "${mz_step}" --stages pacman --usual 20 "${mz_verbose[@]}" "Removing packages" -- "$@" ;;
			paccache\ *) "${mz_su_cmd}" "${mz_step}" --usual 20 "${mz_verbose[@]}" "Deleting old package files" -- "$@" ;;
			checkservices\ *) "${mz_su_cmd}" "${mz_step}" --capture --usual 15 --after 0.5 "Checking which services need a restart" -- "$@" 2>&"${mz_ui}" ;;
			systemctl\ restart\ *) "${mz_su_cmd}" "${mz_step}" --usual 15 "${mz_verbose[@]}" "Restarting ${*:3}" -- "$@" ;;
			*) "${mz_su_cmd}" "$@" ;;
		esac
	}
	# Upstream's checks run first and choose the command (sudo, doas, run0); after them our function takes its place.
	eval "mz_upstream_$(declare -f check_su_cmd)"
	check_su_cmd() { mz_upstream_check_su_cmd; mz_su_cmd=${su_cmd}; [ "${option}" != -s ] && [ "${option}" != --services ] || su_cmd=mz_su; }
	eval "mz_upstream_$(declare -f check_diff_prog)"
	check_diff_prog() {
		mz_upstream_check_diff_prog
		if [ -n "${diff_prog}" ] && [ "${#diff_prog_opt[@]}" -eq 0 ]; then diff_prog_opt=(env "DIFFPROG=${diff_prog}"); fi
		su_cmd=mz_su
	}
	eval "mz_upstream_$(declare -f quit_msg)"
	quit_msg() {
		local root
		root=$(find /var/log/mesmerize -maxdepth 1 -name '*-update.log' -newer "${mz_stamp}" 2> /dev/null | sort | tail -1)
		case "${option}" in ""|-d|--devel) mz_read --usual 3 --after 0.5 "Looking at what is left as it is" -- "${mz_here}/left-alone" --quiet-check "${mz_stamp}.said" ;; esac
		echo "The full output of this update: ${MESMERIZE_STEP_LOG}${root:+ and ${root}}"
		mz_upstream_quit_msg
	}
	mz_stamp=${MESMERIZE_STEP_LOG}.start
	touch "${mz_stamp}"
	eval "mz_upstream_$(declare -f cleanup)"
	cleanup() { rm -f "${mz_stamp}" "${mz_stamp}.said"; mz_upstream_cleanup; }
}

# Only where a person is waiting: not for the hourly check, the tray, the help and so on.
case "${option}" in
	""|-d|--devel|-l|--list|-s|--services|-n|--news) [ -x "${mz_step}" ] && mz_wrap ;;
esac
