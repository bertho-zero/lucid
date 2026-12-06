(impl-trait .dao-traits.proposal-script)
(define-public (execute) (contract-call? .dao-treasury withdraw .wstx u500 .dao-multisig))
