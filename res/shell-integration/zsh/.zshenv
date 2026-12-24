# Mesmerize shell integration: run the user's own .zshenv (see .zshrc in this folder).
if [[ -r "${MESMERIZE_USER_ZDOTDIR:-$HOME}/.zshenv" ]]; then
    source "${MESMERIZE_USER_ZDOTDIR:-$HOME}/.zshenv"
fi
