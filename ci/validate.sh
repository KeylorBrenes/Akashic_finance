#!/usr/bin/env bash
# AES — Validations: build, lint and tests of the whole product. Since 2.5 the stack lives in one adapter,
# ci/stack.sh (stack_validate); this file stays as the command every role knows.
# First the stack contract (2.22.0): a language or an ecosystem the adapter does not declare fails here, in a
# second, as it would fail CI (a project's PR #64 learned of an undeclared 'sql' minutes into its CI). Its tools
# (--tools) are aes-doctor.sh's: a machine may build without the audit's tools.
here=$(dirname "$0")
bash "$here/stack-check.sh" || exit 1
exec bash "$here/stack.sh" validate "$@"
