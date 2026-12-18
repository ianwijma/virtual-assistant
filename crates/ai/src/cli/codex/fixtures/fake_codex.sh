#!/bin/sh
# A stand-in for `codex`, for the tests. It answers the few calls the
# backend makes. A turn echoes how the process was started, so the test can
# see it. A turn whose text says "crash" ends the process in the middle.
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

turns=0
key_in_message=no
while IFS= read -r line; do
  # The requests are written with the id first.
  id=${line#*\"id\":}
  id=${id%%,*}
  case "$line" in
    *'"method":"initialize"'*)
      echo "{\"id\":$id,\"result\":{\"userAgent\":\"fake\",\"codexHome\":\"x\"}}"
      ;;
    *'"method":"thread/start"'*|*'"method":"thread/resume"'*)
      case "$line" in *'Bearer secret-key'*) key_in_message=yes ;; esac
      echo "{\"id\":$id,\"result\":{\"thread\":{\"id\":\"thread-1\",\"turns\":[]}}}"
      ;;
    *'"method":"turn/start"'*)
      turns=$((turns + 1))
      turn="turn-$turns"
      echo "{\"id\":$id,\"result\":{\"turn\":{\"id\":\"$turn\",\"status\":\"inProgress\"}}}"
      echo "{\"method\":\"turn/started\",\"params\":{\"threadId\":\"thread-1\",\"turn\":{\"id\":\"$turn\",\"status\":\"inProgress\"}}}"
      case "$line" in *crash*) exit 1 ;; esac
      echo "{\"method\":\"item/started\",\"params\":{\"item\":{\"type\":\"mcpToolCall\",\"id\":\"call-$turns\",\"tool\":\"lists_add_item\"},\"threadId\":\"thread-1\",\"turnId\":\"$turn\"}}"
      echo "{\"method\":\"item/completed\",\"params\":{\"item\":{\"type\":\"mcpToolCall\",\"id\":\"call-$turns\",\"tool\":\"lists_add_item\"},\"threadId\":\"thread-1\",\"turnId\":\"$turn\"}}"
      echo "{\"method\":\"item/agentMessage/delta\",\"params\":{\"threadId\":\"thread-1\",\"turnId\":\"$turn\",\"itemId\":\"m\",\"delta\":\"home=$CODEX_HOME args=$* key_in_message=$key_in_message\"}}"
      echo "{\"method\":\"turn/completed\",\"params\":{\"threadId\":\"thread-1\",\"turn\":{\"id\":\"$turn\",\"status\":\"completed\",\"error\":null}}}"
      ;;
    *'"method":"thread/revert"'*)
      echo "reverted $line" >> "$CODEX_HOME/log"
      echo "{\"id\":$id,\"result\":{\"thread\":{\"id\":\"thread-1\"}}}"
      ;;
    *'"method":"thread/unsubscribe"'*)
      echo "{\"id\":$id,\"result\":{}}"
      ;;
  esac
done
