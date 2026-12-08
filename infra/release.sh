#!/usr/bin/env bash
# Releases an image that is already in ECR: sends instance-release.sh to the instance through SSM, waits for
# it and fails when it fails. The CI deploy job runs it after pushing the image; run it by hand to go back to
# an earlier tag.
#
#   ./release.sh IMAGE               for example 520847769440.dkr.ecr.mx-central-1.amazonaws.com/pagacontufoto-api:20261207061444
#   ./release.sh --rehearse IMAGE    only starts IMAGE on a copy of the database; the live API is not touched
#
# CI sets INSTANCE_ID and AWS_REGION. On a laptop they come from `tofu output` and the personal profile.
set -euo pipefail

MODE=release
if [ "${1:-}" = "--rehearse" ]; then
  MODE=rehearse
  shift
fi
IMAGE="${1:?usage: release.sh [--rehearse] IMAGE}"
HERE="$(cd "$(dirname "$0")" && pwd)"
REGION="${AWS_REGION:-mx-central-1}"

[[ "$IMAGE" =~ ^[0-9]+\.dkr\.ecr\.[a-z0-9-]+\.amazonaws\.com/[a-z0-9._/-]+:[A-Za-z0-9._-]+$ ]] ||
  { echo "Not an ECR image reference: $IMAGE" >&2; exit 1; }
if [ -z "${INSTANCE_ID:-}" ]; then
  INSTANCE_ID="$(cd "$HERE" && tofu output -raw instance_id)"
  export AWS_PROFILE="${AWS_PROFILE:-personal}"
fi

params="$(mktemp)"
trap 'rm -f "$params"' EXIT
script="$(base64 <"$HERE/instance-release.sh" | tr -d '\n')"
python3 -I -c 'import json, sys; print(json.dumps({"commands": [sys.argv[1]], "executionTimeout": ["1800"]}))' \
  "f=\$(mktemp) && echo $script | base64 -d > \$f && bash \$f $IMAGE $REGION $MODE; status=\$?; rm -f \$f; exit \$status" >"$params"

command_id="$(aws ssm send-command --region "$REGION" --instance-ids "$INSTANCE_ID" \
  --document-name AWS-RunShellScript --comment "pagacontufoto $MODE ${IMAGE##*:}" \
  --parameters "file://$params" --query Command.CommandId --output text)"
echo "SSM command $command_id"

status=Pending
for _ in $(seq 1 360); do
  sleep 5
  status="$(aws ssm get-command-invocation --region "$REGION" --command-id "$command_id" \
    --instance-id "$INSTANCE_ID" --query Status --output text 2>/dev/null || echo Pending)"
  case "$status" in
    Pending | InProgress | Delayed) ;;
    *) break ;;
  esac
done

aws ssm get-command-invocation --region "$REGION" --command-id "$command_id" --instance-id "$INSTANCE_ID" \
  --query '[StandardOutputContent, StandardErrorContent]' --output text
[ "$status" = Success ] || { echo "The release ended as $status." >&2; exit 1; }
