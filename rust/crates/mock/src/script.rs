//! The fixed product meeting that the mock "hears". Transcriptions return one sentence per
//! request, in order, cycling; the canned meeting notes and archive answers describe the same
//! meeting so an end-to-end run reads consistently.

pub const MEETING_TITLE: &str = "Weekly product sync: mobile checkout redesign";

pub const MEETING_SCRIPT: [&str; 30] = [
    "Okay, let's get started, thanks everyone for joining the weekly product sync.",
    "The main topic today is the mobile checkout redesign and whether we can still hit the March launch.",
    "Priya, do you want to start with where design is at?",
    "Sure, the new checkout flow is down from five screens to three, and the prototype tested well with twelve customers last week.",
    "The biggest complaint was that people couldn't find the promo code field, so we moved it above the order total.",
    "Great, and Marcus, how are we tracking on the payment integration?",
    "We finished the Stripe migration on Android, but iOS is about a week behind because of an Apple Pay certificate issue.",
    "I'm working with Apple developer support and I expect a fix by Thursday.",
    "Does that put the March fourteenth date at risk?",
    "Not yet, we still have about eight days of buffer before code freeze.",
    "Okay, let's keep March fourteenth as the launch date and revisit it next Monday if iOS is still blocked.",
    "On analytics, conversion on the current checkout is sitting at about two point eight percent.",
    "Our goal for the redesign is to get that above three point five percent within the first month.",
    "I'd like us to launch as an A/B test rather than a full rollout.",
    "That makes sense, it also gives us a clean rollback if something goes wrong with payments.",
    "Agreed, we'll run a fifty-fifty split for the first two weeks.",
    "What about guest checkout, are we including it in this release?",
    "I think we have to, almost forty percent of abandoned carts come from people who don't want to create an account.",
    "The risk is fraud, since guest orders have a higher chargeback rate.",
    "Can we add address verification for guest orders and keep the fraud rules we already have?",
    "Yes, that's about two days of work, I can take that.",
    "Perfect, so Sofia owns address verification for guest checkout.",
    "One open question is whether legal needs to review the new terms checkbox.",
    "Elena, can you check with legal today?",
    "I'll ask them this afternoon, but I don't know how long their review will take.",
    "We should also make sure customer support has the new help articles before launch.",
    "Daniel, can you draft those by the end of next week?",
    "Yes, I'll have drafts ready by Friday the seventh.",
    "Last thing, we still haven't decided whether to localize the flow for the German market in this release, so let's park that until we see the A/B test results.",
    "Okay, that's everything, thanks all, I'll send the notes after the call.",
];

/// Markdown notes for [`MEETING_SCRIPT`], with the four sections `generateMeetingNotes` asks for.
pub const MEETING_NOTES: &str = "## Summary
The weekly product sync reviewed the mobile checkout redesign and kept the March 14 launch date. Design cut checkout from five screens to three and moved the promo code field above the order total after testing with twelve customers. Android has finished the Stripe migration; iOS is about a week behind because of an Apple Pay certificate issue. The redesign aims to lift checkout conversion from about 2.8% to above 3.5% within the first month.

## Decisions
- Keep March 14 as the launch date and revisit it next Monday if iOS is still blocked.
- Launch as an A/B test with a 50/50 split for the first two weeks instead of a full rollout.
- Include guest checkout in this release, with address verification and the existing fraud rules.
- Park German localization until the A/B test results are in.

## Action items
- **Marcus**: Fix the Apple Pay certificate issue with Apple developer support (expected by Thursday).
- **Sofia**: Add address verification for guest orders (about two days of work).
- **Elena**: Ask legal whether the new terms checkbox needs review (this afternoon).
- **Daniel**: Draft the customer support help articles (by Friday the 7th).

## Open questions
- How long will legal's review of the terms checkbox take?
- Should the checkout flow be localized for the German market in this release?
- Will iOS be unblocked before code freeze, or does the launch date move?";
