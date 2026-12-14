#!/usr/bin/env bash
# AES — Validations: build, lint and tests of the whole product. Since 2.5 the stack lives in one adapter,
# ci/stack.sh (stack_validate); this file stays as the command every role knows.
exec bash "$(dirname "$0")/stack.sh" validate "$@"
