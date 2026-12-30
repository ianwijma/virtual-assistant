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
        "version": {
          "major": 1,
          "minor": 0
        },
        "app_version": "0.1.0",
        "capabilities": {
          "screen": true,
          "character": "live",
          "text_input": true,
          "microphone": false,
          "speaker": false,
          "wake_word_on_device": false,
          "media": false,
          "notifications_source": false,
          "notifications_actions": false,
          "clipboard": false,
          "window_control": false,
          "open_settings": false,
          "start_applications": false,
          "always_on": false,
          "idle_screen": false,
          "admin_panel": false,
          "web_app": false,
          "can_ring_now": false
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
        "version": {
          "major": 1,
          "minor": 0
        },
        "server_version": "0.1.0",
        "household_name": "Home"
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
        "email": "alex@example.com",
        "code": "123456"
      }
    }
  },
  {
    "step": "device",
    "envelope": {
      "type": "signin.register",
      "id": 4,
      "body": {
        "kind": "personal",
        "form": "desktop",
        "name": "Desk",
        "capabilities": {
          "screen": true,
          "character": "live",
          "text_input": true,
          "microphone": false,
          "speaker": false,
          "wake_word_on_device": false,
          "media": false,
          "notifications_source": false,
          "notifications_actions": false,
          "clipboard": false,
          "window_control": false,
          "open_settings": false,
          "start_applications": false,
          "always_on": false,
          "idle_screen": false,
          "admin_panel": false,
          "web_app": false,
          "can_ring_now": false
        }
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
        "person": "person-1",
        "role": "member"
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
            "log": {
              "person": "person-1"
            },
            "after": 0
          },
          {
            "log": "household",
            "after": 0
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
        "log": "household",
        "events": [
          {
            "seq": 1,
            "kind": "list.created",
            "record_key": "list:list-shopping",
            "at": 1700000000000,
            "data": {
              "list": "list-shopping",
              "name": "Shopping"
            }
          }
        ]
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
    "step": "server",
    "envelope": {
      "type": "sync.followed",
      "id": 5,
      "re": 5,
      "body": {}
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
        "version": {
          "major": 1,
          "minor": 0
        },
        "app_version": "0.1.0",
        "credential": "credential-1",
        "capabilities": {
          "screen": true,
          "character": "live",
          "text_input": true,
          "microphone": false,
          "speaker": false,
          "wake_word_on_device": false,
          "media": false,
          "notifications_source": false,
          "notifications_actions": false,
          "clipboard": false,
          "window_control": false,
          "open_settings": false,
          "start_applications": false,
          "always_on": false,
          "idle_screen": false,
          "admin_panel": false,
          "web_app": false,
          "can_ring_now": false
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
        "version": {
          "major": 1,
          "minor": 0
        },
        "server_version": "0.1.0",
        "household_name": "Home",
        "device": "device-1",
        "person": "person-1",
        "role": "member"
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
            "log": {
              "person": "person-1"
            },
            "after": 0
          },
          {
            "log": "household",
            "after": 1
          }
        ]
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "sync.followed",
      "id": 2,
      "re": 2,
      "body": {}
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
            "log": "household",
            "kind": "list.item_added",
            "data": {
              "list": "list-shopping",
              "item": "local-1",
              "text": "milk"
            }
          }
        ]
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "sync.push_result",
      "id": 3,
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
      "id": 4,
      "body": {
        "log": "household",
        "events": [
          {
            "seq": 2,
            "kind": "list.item_added",
            "by": "person-1",
            "at": 1700000002000,
            "data": {
              "list": "list-shopping",
              "item": "local-1",
              "text": "milk"
            }
          }
        ]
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
      "id": 5,
      "body": {
        "line": 1,
        "from": "typed",
        "append": "Add eggs to the shopping list",
        "done": true
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "voice.state",
      "id": 6,
      "body": {
        "state": "thinking",
        "muted": false,
        "notification_arrived": false
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "sync.events",
      "id": 7,
      "body": {
        "log": "household",
        "events": [
          {
            "seq": 3,
            "kind": "list.item_added",
            "record_key": "list:list-shopping/item:fake-item-1",
            "by": "person-1",
            "at": 1700000003000,
            "data": {
              "list": "list-shopping",
              "item": "fake-item-1",
              "text": "eggs"
            }
          }
        ]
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
      "id": 8,
      "body": {
        "state": "speaking",
        "muted": false,
        "notification_arrived": false
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "voice.text",
      "id": 9,
      "body": {
        "line": 2,
        "from": "assistant",
        "append": "I've added",
        "done": false
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "voice.text",
      "id": 10,
      "body": {
        "line": 2,
        "from": "assistant",
        "append": " eggs to",
        "done": false
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "voice.text",
      "id": 11,
      "body": {
        "line": 2,
        "from": "assistant",
        "append": " Shopping.",
        "done": true
      }
    }
  },
  {
    "step": "server",
    "envelope": {
      "type": "voice.state",
      "id": 12,
      "body": {
        "state": "idle",
        "muted": false,
        "notification_arrived": false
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
      "id": 13,
      "re": 7,
      "body": {}
    }
  }
];
