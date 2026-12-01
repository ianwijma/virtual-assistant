// biome-ignore-all format: generated
// biome-ignore-all lint: generated
// Generated from crates/protocol. Do not edit by hand.
// To regenerate, run:
//   HEEM_UPDATE_TYPES=1 cargo nextest run -p heem-protocol generated_types_are_current

export type MessageId = number;

export type Envelope = { 
/**
 * The message name, for example `session.hello`.
 */
type: string, 
/**
 * The id the sender gave this message.
 */
id: MessageId, 
/**
 * The id of the message this one answers. Left out when absent.
 */
re?: MessageId, 
/**
 * The message's own fields. Their shape depends on `type`.
 */
body: unknown, };
