# Mesmerize (package mesmerize-readline-defaults): readline uses the Mesmerize defaults, which
# include /etc/inputrc and ~/.inputrc themselves. Sourced by login shells, so the whole desktop
# session (start-cosmic runs through a login shell) and TTY/SSH logins get it. An INPUTRC you set
# yourself is left alone.
if [ -z "${INPUTRC-}" ] && [ -r /usr/share/mesmerize/readline/inputrc ]; then
    export INPUTRC=/usr/share/mesmerize/readline/inputrc
fi
