#!/bin/sh

for arg in "$@"; do
    if [ "$arg" = --replace-all ]; then
        reject_push_url=1
    elif [ "${reject_push_url:-0}" = 1 ] && [ "$arg" = remote.origin.pushurl ]; then
        exit 1
    fi
done

exec git "$@"
