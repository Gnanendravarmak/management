#!/usr/bin/env bash
set -euo pipefail

API_URL="${API_URL:-http://127.0.0.1:3000}"
ADMIN_EMAIL="${ADMIN_EMAIL:-admin@example.com}"
ADMIN_PASSWORD="${ADMIN_PASSWORD:-ChangeThisAdminPassword123!}"
JAMES_EMAIL="${JAMES_EMAIL:-jamesbond@example.com}"
JAMES_PASSWORD="${JAMES_PASSWORD:-ChangeThisJamesPassword123!}"

command -v curl >/dev/null || { echo "curl is required" >&2; exit 1; }
command -v jq >/dev/null || { echo "jq is required" >&2; exit 1; }

post_json() { curl -fsS -X POST "$1" -H 'Content-Type: application/json' -d "$2"; }

printf '\n[1/9] Seed users\n'
curl -fsS -X POST "$API_URL/seed/users" | jq .

printf '\n[2/9] Start Admin login\n'
ADMIN_LOGIN=$(post_json "$API_URL/auth/login" "$(jq -nc --arg e "$ADMIN_EMAIL" --arg p "$ADMIN_PASSWORD" '{email:$e,password:$p}')")
ADMIN_CHALLENGE=$(jq -r '.login_challenge_id' <<<"$ADMIN_LOGIN")
[[ -n "$ADMIN_CHALLENGE" && "$ADMIN_CHALLENGE" != null ]]

printf '\n[3/9] Read Admin development OTP\n'
ADMIN_MAIL=$(curl -fsS "$API_URL/dev/email-logs/latest")
ADMIN_OTP=$(jq -r '.latest.code' <<<"$ADMIN_MAIL")
[[ -n "$ADMIN_OTP" && "$ADMIN_OTP" != null ]]

printf '\n[4/9] Verify Admin 2FA\n'
ADMIN_TOKEN=$(post_json "$API_URL/auth/verify-2fa" "$(jq -nc --arg id "$ADMIN_CHALLENGE" --arg code "$ADMIN_OTP" '{login_challenge_id:$id,code:$code}')" | jq -r '.access_token')
[[ -n "$ADMIN_TOKEN" && "$ADMIN_TOKEN" != null ]]

printf '\n[5/9] Create exactly five tasks\n'
TASK_IDS=()
TITLES=("Prepare API design" "Implement authentication" "Write integration tests" "Review database schema" "Update documentation")
PRIORITIES=(high medium low medium low)
for i in 0 1 2 3 4; do
  BODY=$(jq -nc --arg title "${TITLES[$i]}" --arg priority "${PRIORITIES[$i]}" '{title:$title,description:"Created by the local validation script",status:"todo",priority:$priority}')
  TASK=$(curl -fsS -X POST "$API_URL/tasks" -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -d "$BODY")
  TASK_IDS+=("$(jq -r '.id' <<<"$TASK")")
  jq '{id,title,status,priority}' <<<"$TASK"
done

printf '\n[6/9] Assign exactly three tasks to James Bond\n'
ASSIGN_BODY=$(jq -nc --arg a "${TASK_IDS[0]}" --arg b "${TASK_IDS[1]}" --arg c "${TASK_IDS[2]}" '{task_ids:[$a,$b,$c]}')
curl -fsS -X POST "$API_URL/tasks/assign" -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -d "$ASSIGN_BODY" | jq .

printf '\n[7/9] James Bond login and 2FA\n'
JAMES_LOGIN=$(post_json "$API_URL/auth/login" "$(jq -nc --arg e "$JAMES_EMAIL" --arg p "$JAMES_PASSWORD" '{email:$e,password:$p}')")
JAMES_CHALLENGE=$(jq -r '.login_challenge_id' <<<"$JAMES_LOGIN")
JAMES_MAIL=$(curl -fsS "$API_URL/dev/email-logs/latest")
JAMES_OTP=$(jq -r '.latest.code' <<<"$JAMES_MAIL")
JAMES_TOKEN=$(post_json "$API_URL/auth/verify-2fa" "$(jq -nc --arg id "$JAMES_CHALLENGE" --arg code "$JAMES_OTP" '{login_challenge_id:$id,code:$code}')" | jq -r '.access_token')

printf '\n[8/9] Verify James Bond cannot create a task (expect 403)\n'
FORBIDDEN_BODY=$(mktemp)
FORBIDDEN_STATUS=$(curl -sS -o "$FORBIDDEN_BODY" -w '%{http_code}' -X POST "$API_URL/tasks" -H "Authorization: Bearer $JAMES_TOKEN" -H 'Content-Type: application/json' -d '{"title":"This must be forbidden"}')
cat "$FORBIDDEN_BODY" | jq .
rm -f "$FORBIDDEN_BODY"
[[ "$FORBIDDEN_STATUS" == "403" ]] || { echo "Expected 403, got $FORBIDDEN_STATUS" >&2; exit 1; }

printf '\n[9/9] Verify cache MISS then HIT and exactly three tasks\n'
FIRST=$(curl -fsS "$API_URL/tasks/view-my-tasks" -H "Authorization: Bearer $JAMES_TOKEN")
SECOND=$(curl -fsS "$API_URL/tasks/view-my-tasks" -H "Authorization: Bearer $JAMES_TOKEN")
jq -e '.user.role == "staff" and .summary.total_assigned_tasks == 3 and (.tasks|length) == 3 and .cache.hit == false' <<<"$FIRST" >/dev/null
jq -e '.user.role == "staff" and .summary.total_assigned_tasks == 3 and (.tasks|length) == 3 and .cache.hit == true' <<<"$SECOND" >/dev/null
jq -n --argjson first "$FIRST" --argjson second "$SECOND" --argjson forbidden_status "$FORBIDDEN_STATUS" '{first_request:$first,second_request:$second,james_bond_create_task_http_status:$forbidden_status}' > validation-output.json
printf '\nSUCCESS: all workflow assertions passed. Results saved to validation-output.json\n'
jq . validation-output.json
