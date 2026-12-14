#!/usr/bin/env bash
# AES — The dependency audit (07 §5). Since 2.5 it lives in the stack adapter, ci/stack.sh (one
# <eco>_audit per declared ecosystem; an ecosystem without one fails). This file stays as the command
# the workflows and the roles know. It blocks a PR only when the PR changes dependencies, and a release.
exec bash "$(dirname "$0")/stack.sh" audit "$@"
