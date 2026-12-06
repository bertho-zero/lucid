(impl-trait .dao-traits.proposal-script)
(define-public (execute) (contract-call? .dao-multisig set-threshold u99))
