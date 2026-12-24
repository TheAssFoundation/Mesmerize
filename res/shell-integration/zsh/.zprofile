# Mesmerize shell integration: run the user's own .zprofile.
if [[ -r "${MESMERIZE_USER_ZDOTDIR:-$HOME}/.zprofile" ]]; then
    source "${MESMERIZE_USER_ZDOTDIR:-$HOME}/.zprofile"
fi
