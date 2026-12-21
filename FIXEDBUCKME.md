# PandaMart FixedBuckMe

Changes on top of PandaMart v7 so business takings, purchases and ATMs keep
working in saves whose BuckMe account is not the one PandaMart was measured on.

## What was wrong

- PandaMart pays into the BuckMe account kind `00fc0216` (the save it was
  measured on, $400,000 per stack). Other saves hold "BuckMe Premium"
  (`26457c8e`), whose stack the title's own add stops at $15,000. Takings were
  never paid ("BuckMe balance no active stack"), or once patched, stopped at the
  limit ("daily deposit 24 of 18450") and retried every minute.
- Past the limit, the extended balance wrote the rest into the stack in memory.
  Those credits never showed in the phone's Transactions, and the overfull stack
  then refused the ATM's deposits.
- A purchase paid in parts gave each part's $1 change back into BuckMe. With
  BuckMe at the title's limit the part was refused and that payer skipped, so a
  $180,000 business could not be bought with $204,873 shown.

## What changed

- `shopbuckme.rs`: the BuckMe kind is found at run time from the title's bank
  figure (the counted account of no other known kind; `00fc0216` wins when
  present). Its native limit is $400,000 for `00fc0216` and $15,000 otherwise.
- The extended balance is opt-in (`LARP_BUCKME_EXTEND=1`). Without it income is
  never written in memory; a stack already over the limit is still charged in
  memory down to it.
- `shopdaily.rs`: daily takings go into BuckMe up to the title's limit, then on
  to the player's next account with room, as the title's own income does (a car
  sold at Pay 'n' Spray with BuckMe full goes on to the next account). The
  receipt settles on its own stack.
- `shopmoney.rs`: a charge part gives its $1 back beside the paying stack,
  which has just made room for it.
- `q6moneylog.rs` (`LARP_Q6_MONEYLOG=1`) and the naming test
  (`LARP_Q6_TXTEST=1`): research aids, off unless asked for.

## Known

- PandaMart's payments still show as "Unknown" in the phone's Transactions.
  None of the fields the title's scripts set on a request
  (`_INVENTORY_SET_TRANSACTION_INFO`, the request's own words) names an
  income; the phone names a payment by its source (the item bought, the Pay 'n'
  Spray sale, the ATM).
