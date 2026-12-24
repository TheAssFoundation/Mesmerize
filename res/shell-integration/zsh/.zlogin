# Mesmerize shell integration: run the user's own .zlogin.
if [[ -r "${MESMERIZE_USER_ZDOTDIR:-$HOME}/.zlogin" ]]; then
    source "${MESMERIZE_USER_ZDOTDIR:-$HOME}/.zlogin"
fi
