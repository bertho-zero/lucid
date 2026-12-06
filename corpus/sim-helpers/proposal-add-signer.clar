(impl-trait .dao-traits.proposal-script)
(define-public (execute) (contract-call? .dao-multisig add-signer .wstx))
