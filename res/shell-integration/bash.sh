# Mesmerize shell integration for bash (OSC 133 command marks).
# Loaded by cosmic-term as: bash --init-file <this file>. It reads the user's own
# ~/.bashrc first, then only adds the marks, so the user's setup is unchanged.
#   A = prompt starts, B = command line starts, C = command output starts,
#   D;<status> = command finished. The terminal draws numbers from these marks;
#   the marks are invisible and do not change text.

if [ -r "$HOME/.bashrc" ]; then
    . "$HOME/.bashrc"
fi

if [ -z "${MESMERIZE_SHELL_INTEGRATION:-}" ]; then
    MESMERIZE_SHELL_INTEGRATION=1

    __mesmerize_precmd() {
        local status=$?
        printf '\033]133;D;%d\007' "$status"
        printf '\033]133;A\007'
        return "$status"
    }

    if [[ "$(declare -p PROMPT_COMMAND 2>/dev/null)" == "declare -a"* ]]; then
        PROMPT_COMMAND=(__mesmerize_precmd "${PROMPT_COMMAND[@]}")
    else
        PROMPT_COMMAND="__mesmerize_precmd${PROMPT_COMMAND:+;$PROMPT_COMMAND}"
    fi

    PS1="${PS1}\[\033]133;B\007\]"
    PS0="${PS0}\[\033]133;C\007\]"
fi
