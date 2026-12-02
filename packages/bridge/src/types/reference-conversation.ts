// biome-ignore-all format: generated
// biome-ignore-all lint: generated
// Generated from crates/core. Do not edit by hand.
// To regenerate, run:
//   HEEM_UPDATE_TYPES=1 cargo nextest run -p heem-core reference_conversation_fixture_is_current

import type { Step } from "./protocol";

export const referenceConversation: Step[] = [
  {
    "step": "device",
    "envelope": {
      "type": "session.hello",
      "id": 1,
      "body": {
        "app_version": "0.1.0",
        "capabilities": {
          "always_on": false,
          "character": "live",
          "clipboard": false,
          "idle_screen": false,
          "media": false,
          "microphone": false,
          "notifications_actions": false,
          "notifications_source": false,
          "screen": true,
          "speaker": false,
          "start_applications": false,
          "text_input": true,
          "wake_word_on_device": false,
          "window_control": false
        },
        "version": {
          "major": 1,
          "minor": 0
        }
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "session.welcome",
      "id": 1,
      "re": 1,
      "body": {
        "household_name": "Home",
        "server_version": "0.1.0",
        "version": {
          "major": 1,
          "minor": 0
        }
      }
    }
  },
  {
    "step": "device",
    "envelope": {
      "type": "signin.email",
      "id": 2,
      "body": {
        "email": "alex@example.com"
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "signin.code_sent",
      "id": 2,
      "re": 2,
      "body": {}
    }
  },
  {
    "step": "device",
    "envelope": {
      "type": "signin.code",
      "id": 3,
      "body": {
        "code": "123456",
        "email": "alex@example.com"
      }
    }
  },
  {
    "step": "device",
    "envelope": {
      "type": "signin.register",
      "id": 4,
      "body": {
        "capabilities": {
          "always_on": false,
          "character": "live",
          "clipboard": false,
          "idle_screen": false,
          "media": false,
          "microphone": false,
          "notifications_actions": false,
          "notifications_source": false,
          "screen": true,
          "speaker": false,
          "start_applications": false,
          "text_input": true,
          "wake_word_on_device": false,
          "window_control": false
        },
        "kind": "personal",
        "name": "Desk"
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "signin.granted",
      "id": 3,
      "re": 4,
      "body": {
        "credential": "credential-1",
        "device": "device-1",
        "person": "person-1"
      }
    }
  },
  {
    "step": "device",
    "envelope": {
      "type": "sync.follow",
      "id": 5,
      "body": {
        "from": [
          {
            "after": 0,
            "log": {
              "person": "person-1"
            }
          },
          {
            "after": 0,
            "log": "household"
          }
        ]
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "sync.events",
      "id": 4,
      "body": {
        "events": [
          {
            "at": 1700000000000,
            "data": {
              "list": "list-shopping",
              "name": "Shopping"
            },
            "kind": "list.created",
            "record_key": "list:list-shopping",
            "seq": 1
          }
        ],
        "log": "household"
      }
    }
  },
  {
    "step": "device",
    "envelope": {
      "type": "sync.read_to",
      "id": 6,
      "body": {
        "log": "household",
        "seq": 1
      }
    }
  },
  {
    "step": "disconnected"
  },
  {
    "step": "reconnected"
  },
  {
    "step": "device",
    "envelope": {
      "type": "session.hello",
      "id": 1,
      "body": {
        "app_version": "0.1.0",
        "capabilities": {
          "always_on": false,
          "character": "live",
          "clipboard": false,
          "idle_screen": false,
          "media": false,
          "microphone": false,
          "notifications_actions": false,
          "notifications_source": false,
          "screen": true,
          "speaker": false,
          "start_applications": false,
          "text_input": true,
          "wake_word_on_device": false,
          "window_control": false
        },
        "credential": "credential-1",
        "version": {
          "major": 1,
          "minor": 0
        }
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "session.welcome",
      "id": 1,
      "re": 1,
      "body": {
        "device": "device-1",
        "household_name": "Home",
        "person": "person-1",
        "server_version": "0.1.0",
        "version": {
          "major": 1,
          "minor": 0
        }
      }
    }
  },
  {
    "step": "device",
    "envelope": {
      "type": "sync.follow",
      "id": 2,
      "body": {
        "from": [
          {
            "after": 0,
            "log": {
              "person": "person-1"
            }
          },
          {
            "after": 1,
            "log": "household"
          }
        ]
      }
    }
  },
  {
    "step": "device",
    "envelope": {
      "type": "sync.push",
      "id": 3,
      "body": {
        "changes": [
          {
            "change": "3f2b8c1e-7a4d-4e9b-9c55-0d1a6b7e2f10",
            "data": {
              "item": "local-1",
              "list": "list-shopping",
              "text": "milk"
            },
            "kind": "list.item_added",
            "log": "household"
          }
        ]
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "sync.push_result",
      "id": 2,
      "re": 3,
      "body": {
        "accepted": [
          {
            "change": "3f2b8c1e-7a4d-4e9b-9c55-0d1a6b7e2f10",
            "seq": 2
          }
        ],
        "refused": []
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "sync.events",
      "id": 3,
      "body": {
        "events": [
          {
            "at": 1700000002000,
            "by": "person-1",
            "data": {
              "item": "local-1",
              "list": "list-shopping",
              "text": "milk"
            },
            "kind": "list.item_added",
            "seq": 2
          }
        ],
        "log": "household"
      }
    }
  },
  {
    "step": "device",
    "envelope": {
      "type": "sync.read_to",
      "id": 4,
      "body": {
        "log": "household",
        "seq": 2
      }
    }
  },
  {
    "step": "device",
    "envelope": {
      "type": "voice.typed",
      "id": 5,
      "body": {
        "assistant": "assistant-1",
        "text": "Add eggs to the shopping list"
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "voice.text",
      "id": 4,
      "body": {
        "append": "Add eggs to the shopping list",
        "done": true,
        "from": "typed",
        "line": 1
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "voice.state",
      "id": 5,
      "body": {
        "muted": false,
        "notification_arrived": false,
        "state": "thinking",
        "winding_down": false
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "sync.events",
      "id": 6,
      "body": {
        "events": [
          {
            "at": 1700000003000,
            "by": "person-1",
            "data": {
              "item": "fake-item-1",
              "list": "list-shopping",
              "text": "eggs"
            },
            "kind": "list.item_added",
            "record_key": "list:list-shopping/item:fake-item-1",
            "seq": 3
          }
        ],
        "log": "household"
      }
    }
  },
  {
    "step": "device",
    "envelope": {
      "type": "sync.read_to",
      "id": 6,
      "body": {
        "log": "household",
        "seq": 3
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "voice.state",
      "id": 7,
      "body": {
        "muted": false,
        "notification_arrived": false,
        "state": "speaking",
        "winding_down": false
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "voice.text",
      "id": 8,
      "body": {
        "append": "I've added",
        "done": false,
        "from": "assistant",
        "line": 2
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "voice.text",
      "id": 9,
      "body": {
        "append": " eggs to",
        "done": false,
        "from": "assistant",
        "line": 2
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "voice.text",
      "id": 10,
      "body": {
        "append": " Shopping.",
        "done": true,
        "from": "assistant",
        "line": 2
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "voice.state",
      "id": 11,
      "body": {
        "muted": false,
        "notification_arrived": false,
        "state": "idle",
        "winding_down": false
      }
    }
  },
  {
    "step": "device",
    "envelope": {
      "type": "health.ping",
      "id": 7,
      "body": {}
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "health.pong",
      "id": 12,
      "re": 7,
      "body": {}
    }
  }
];
