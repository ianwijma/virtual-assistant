#!/bin/sh
# A stand-in for `claude`, for the tests. It answers the few calls the
# backend makes. A turn echoes its home folder, and the turn "args" its
# arguments, so the test can see how it was started.
case "$1" in
  --version)
    echo "2.1.348 (Claude Code)"
    exit 0
    ;;
  auth)
    echo '{"loggedIn":true,"authMethod":"claude.ai"}'
    exit 0
    ;;
esac

# A process whose prompt is "stall-input" never reads its input.
case "$*" in
  *stall-input*)
    exec sleep 60
    ;;
  # What Claude Code 2.1.348 writes at its start when it is asked to resume a
  # session it does not know. It then waits until its input closes.
  *'--resume unknown-session'*)
    echo 'No conversation found with session ID: unknown-session' >&2
    echo '{"type":"result","subtype":"error_during_execution","duration_ms":0,"duration_api_ms":0,"is_error":true,"num_turns":0,"stop_reason":null,"session_id":"unknown-session","total_cost_usd":0,"usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0},"modelUsage":{},"permission_denials":[],"errors":["No conversation found with session ID: unknown-session"],"startup_failure_reason":"resume_target_not_found","result_index":0}'
    exec cat > /dev/null
    ;;
esac

while IFS= read -r line; do
  case "$line" in
    # The turn "wait" answers only when it is interrupted.
    *'"content":"wait"'*)
      echo '{"type":"system","subtype":"init","session_id":"fake-session","tools":[]}'
      IFS= read -r line
      case "$line" in
        *'"control_request"'*)
          echo '{"type":"result","subtype":"error_during_execution","is_error":true,"terminal_reason":"aborted_streaming","errors":["x"]}'
          ;;
      esac
      ;;
    # The turn "die" ends the process without a result.
    *'"content":"die"'*)
      exit 1
      ;;
    # The turn "last" writes its result and ends the process at once.
    *'"content":"last"'*)
      echo '{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["the real error"]}'
      exit 0
      ;;
    # The turn "args" answers with the arguments the process got.
    *'"content":"args"'*)
      echo '{"type":"system","subtype":"init","session_id":"fake-session","tools":[]}'
      echo "{\"type\":\"stream_event\",\"event\":{\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"args=$*\"}}}"
      echo '{"type":"result","subtype":"success","is_error":false,"result":"done"}'
      ;;
    # How much of the plan is used. With a file "no-plan" in its home it answers as
    # the real tool does when nobody is signed in with a plan.
    *'"get_usage"'*)
      echo '{"type":"system","subtype":"status"}'
      if [ -e "$CLAUDE_CONFIG_DIR/no-plan" ]; then
        limits='"rate_limits_available":false,"rate_limits":null'
      else
        limits='"rate_limits_available":true,"rate_limits":{"five_hour":{"utilization":86,"utilization_precise":86.4,"resets_at":"2026-12-28T16:00:00.123456+00:00"},"seven_day":{"utilization":41,"resets_at":null},"seven_day_opus":null,"model_scoped":[{"display_name":"Fable","utilization":7,"resets_at":null}],"extra_usage":{"is_enabled":false,"monthly_limit":null,"used_credits":null,"utilization":null}}'
      fi
      echo "{\"type\":\"control_response\",\"response\":{\"subtype\":\"success\",\"request_id\":\"heem-usage\",\"response\":{\"session\":{\"total_cost_usd\":0},\"subscription_type\":\"max\",$limits,\"behaviors\":null}}}"
      ;;
    # A rewind writes the id it was asked to go back to, and says it did.
    # With a file "refuse-rewind" in its home it refuses, as the real tool
    # does. With a file "chatty-rewind" it never answers and keeps writing
    # other lines.
    *'"rewind_conversation"'*)
      if [ -e "$CLAUDE_CONFIG_DIR/chatty-rewind" ]; then
        while :; do
          echo '{"type":"system","subtype":"status"}'
          sleep 0.05
        done
      fi
      id=${line#*\"request_id\":\"}
      id=${id%%\"*}
      if [ -e "$CLAUDE_CONFIG_DIR/refuse-rewind" ]; then
        echo "{\"type\":\"control_response\",\"response\":{\"subtype\":\"success\",\"request_id\":\"$id\",\"response\":{\"rewound\":false,\"error\":\"target not found\",\"reason\":\"target_not_found\"}}}"
        continue
      fi
      target=${line#*\"target_message_uuid\":\"}
      target=${target%%\"*}
      echo "$target" > "$CLAUDE_CONFIG_DIR/rewound"
      echo "{\"type\":\"control_response\",\"response\":{\"subtype\":\"success\",\"request_id\":\"$id\",\"response\":{\"rewound\":true}}}"
      ;;
    *'"type":"user"'*)
      # The ids of the messages it was given, one a line.
      message=${line#*\"uuid\":\"}
      echo "${message%%\"*}" >> "$CLAUDE_CONFIG_DIR/messages"
      echo '{"type":"system","subtype":"init","session_id":"fake-session","tools":[]}'
      echo '{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"home="}}}'
      echo "{\"type\":\"stream_event\",\"event\":{\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"$CLAUDE_CONFIG_DIR\"}}}"
      echo '{"type":"result","subtype":"success","is_error":false,"result":"done","usage":{"input_tokens":2,"output_tokens":3}}'
      ;;
  esac
done
