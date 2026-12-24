# Mesmerize shell integration for zsh (OSC 133 command marks).
# cosmic-term sets ZDOTDIR to this folder and MESMERIZE_USER_ZDOTDIR to the user's own
# folder; the user's .zshrc runs first, then the marks are added.

_mesmerize_user_zdotdir="${MESMERIZE_USER_ZDOTDIR:-$HOME}"
if [[ -r "$_mesmerize_user_zdotdir/.zshrc" ]]; then
    source "$_mesmerize_user_zdotdir/.zshrc"
fi

if [[ -z "$MESMERIZE_SHELL_INTEGRATION" ]]; then
    export MESMERIZE_SHELL_INTEGRATION=1

    # Not named "status": zsh's $status is a read-only special parameter.
    __mesmerize_precmd() {
        local exit_code=$?
        printf '\e]133;D;%d\a' "$exit_code"
        printf '\e]133;A\a'
        return $exit_code
    }
    __mesmerize_preexec() {
        printf '\e]133;C\a'
    }

    precmd_functions=(__mesmerize_precmd $precmd_functions)
    preexec_functions=(__mesmerize_preexec $preexec_functions)
    PS1+=$'%{\e]133;B\a%}'
fi
