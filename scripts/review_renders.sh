#!/bin/sh
# review_renders.sh - Show every golden scene a branch changed.
#
# Usage: scripts/review_renders.sh [base-ref]     (default: origin/main)
#
# lumina's review, run on this crate's tests: lumina's scripts/review_renders.sh
# explains it. Every render compared with a golden is collected under the
# golden's name, so the page pairs each scene with its render at the
# merge-base. The base builds in ../lumina-ui-review-base, against the same
# ../lumina as the branch, and the page is target/review/index.html.
set -eu

export REVIEW_FEATURES=testing REVIEW_TESTS=--tests
exec "$(cd "$(dirname "$0")/../.." && pwd)/lumina/scripts/review_renders.sh" "$@"
