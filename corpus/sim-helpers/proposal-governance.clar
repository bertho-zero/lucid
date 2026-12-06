(impl-trait .dao-traits.proposal-script)
(define-public (execute)
  (begin
    (try! (contract-call? .dao-multisig set-threshold u3))
    (try! (contract-call? .dao-multisig set-default-expiry-duration u100000))
    (try! (contract-call? .dao-multisig schedule-impl-update .wstx))
    (try! (contract-call? .dao-multisig remove-signer .wstx))
    (contract-call? .dao-multisig cancel-impl-update)))
