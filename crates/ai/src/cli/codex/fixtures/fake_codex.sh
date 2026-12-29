#!/bin/sh
# A stand-in for `codex`, for the tests. It answers the few calls the
# backend makes. A turn echoes how the process was started, so the test can
# see it. A turn whose text says "crash" ends the process in the middle,
# one that says "hang" goes silent until it is interrupted, one that says
# "exit" ends the process right after its last line, one that says
# "chatter" sends a line every tenth of a second for three seconds, and one
# that says "approve" asks to run a command and ends once it is answered.
# One that says "vanish" ends the process before the reply, and one that
# says "close input" stops reading, then ends the turn. An open whose
# prompt says "slow open" is answered after half a second.
# Every line it reads is logged. Each new thread gets the next number.
case "$1" in
  --version)
    echo "codex-cli 0.174.0"
    exit 0
    ;;
  login)
    echo "Logged in using ChatGPT"
    exit 0
    ;;
esac

threads=0
turns=0
key_in_message=no
while IFS= read -r line; do
  # The requests are written with the id first.
  id=${line#*\"id\":}
  id=${id%%,*}
  echo "$line" >> "$CODEX_HOME/log"
  case "$line" in
    *'"threadId":"'*)
      thread=${line#*\"threadId\":\"}
      thread=${thread%%\"*}
      ;;
  esac
  case "$line" in
    *'"method":"initialize"'*)
      echo "{\"id\":$id,\"result\":{\"userAgent\":\"fake\",\"codexHome\":\"x\"}}"
      ;;
    *'"method":"thread/resume"'*'"threadId":"unknown-thread"'*)
      echo "{\"id\":$id,\"error\":{\"code\":-32600,\"message\":\"no rollout found for thread id unknown-thread\"}}"
      ;;
    *'"method":"thread/start"'*|*'"method":"thread/resume"'*)
      # A file `lost` in the home: no thread can be resumed.
      case "$line" in
        *'"method":"thread/resume"'*)
          if [ -f "$CODEX_HOME/lost" ]; then
            echo "{\"id\":$id,\"error\":{\"code\":-32600,\"message\":\"no rollout found for thread id $thread\"}}"
            continue
          fi
          ;;
      esac
      case "$line" in *'Bearer secret-key'*) key_in_message=yes ;; esac
      case "$line" in *'slow open'*) sleep 0.5 ;; esac
      case "$line" in
        *'"method":"thread/start"'*)
          threads=$((threads + 1))
          thread="thread-$threads"
          ;;
      esac
      echo "{\"id\":$id,\"result\":{\"thread\":{\"id\":\"$thread\",\"turns\":[]}}}"
      ;;
    *'"method":"turn/start"'*)
      turns=$((turns + 1))
      turn="turn-$turns"
      case "$line" in *vanish*) exit 1 ;; esac
      echo "{\"id\":$id,\"result\":{\"turn\":{\"id\":\"$turn\",\"status\":\"inProgress\"}}}"
      echo "{\"method\":\"turn/started\",\"params\":{\"threadId\":\"$thread\",\"turn\":{\"id\":\"$turn\",\"status\":\"inProgress\"}}}"
      case "$line" in
        *crash*) exit 1 ;;
        *'close input'*)
          exec 0<&-
          sleep 0.3
          echo "{\"method\":\"turn/completed\",\"params\":{\"threadId\":\"$thread\",\"turn\":{\"id\":\"$turn\",\"status\":\"completed\",\"error\":null}}}"
          sleep 3
          exit 0
          ;;
        *hang*) continue ;;
        *chatter*)
          (
            for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30; do
              echo "{\"method\":\"item/agentMessage/delta\",\"params\":{\"threadId\":\"$thread\",\"turnId\":\"$turn\",\"itemId\":\"m\",\"delta\":\".\"}}"
              sleep 0.1
            done
          ) &
          continue
          ;;
        *approve*)
          echo "{\"id\":\"approval-1\",\"method\":\"item/commandExecution/requestApproval\",\"params\":{\"threadId\":\"$thread\",\"turnId\":\"$turn\",\"itemId\":\"cmd-1\",\"command\":\"touch x\"}}"
          continue
          ;;
      esac
      echo "{\"method\":\"item/started\",\"params\":{\"item\":{\"type\":\"mcpToolCall\",\"id\":\"call-$turns\",\"tool\":\"lists_add_item\"},\"threadId\":\"$thread\",\"turnId\":\"$turn\"}}"
      echo "{\"method\":\"item/completed\",\"params\":{\"item\":{\"type\":\"mcpToolCall\",\"id\":\"call-$turns\",\"tool\":\"lists_add_item\"},\"threadId\":\"$thread\",\"turnId\":\"$turn\"}}"
      echo "{\"method\":\"item/agentMessage/delta\",\"params\":{\"threadId\":\"$thread\",\"turnId\":\"$turn\",\"itemId\":\"m\",\"delta\":\"home=$CODEX_HOME args=$* key_in_message=$key_in_message\"}}"
      echo "{\"method\":\"turn/completed\",\"params\":{\"threadId\":\"$thread\",\"turn\":{\"id\":\"$turn\",\"status\":\"completed\",\"error\":null}}}"
      case "$line" in *exit*) exit 0 ;; esac
      ;;
    *'"id":"approval-1"'*)
      # The answer to the approval: the turn ends.
      echo "{\"method\":\"turn/completed\",\"params\":{\"threadId\":\"$thread\",\"turn\":{\"id\":\"$turn\",\"status\":\"completed\",\"error\":null}}}"
      ;;
    *'"method":"turn/interrupt"'*)
      echo "{\"id\":$id,\"result\":{}}"
      echo "{\"method\":\"turn/completed\",\"params\":{\"threadId\":\"$thread\",\"turn\":{\"id\":\"$turn\",\"status\":\"interrupted\",\"error\":null}}}"
      ;;
    *'"method":"thread/revert"'*)
      echo "{\"id\":$id,\"result\":{\"thread\":{\"id\":\"$thread\"}}}"
      ;;
    # A file `no-plan` in the home: what the real tool answers without a plan.
    *'"method":"account/rateLimits/read"'*)
      if [ -f "$CODEX_HOME/no-plan" ]; then
        echo "{\"id\":$id,\"error\":{\"code\":-32600,\"message\":\"codex account authentication required to read rate limits\"}}"
        continue
      fi
      main='{"limitId":"codex","limitName":null,"primary":{"usedPercent":12,"windowDurationMins":300,"resetsAt":1798473600},"secondary":{"usedPercent":30,"windowDurationMins":10080,"resetsAt":null}}'
      other='{"limitId":"a_model","limitName":"A model","primary":{"usedPercent":5,"windowDurationMins":1440,"resetsAt":null},"secondary":null}'
      echo "{\"id\":$id,\"result\":{\"ordinaryUsageAllowed\":true,\"rateLimits\":$main,\"rateLimitsByLimitId\":{\"a_model\":$other,\"codex\":$main},\"accountId\":null}}"
      ;;
    *'"method":"thread/unsubscribe"'*)
      echo "{\"id\":$id,\"result\":{}}"
      ;;
  esac
done
