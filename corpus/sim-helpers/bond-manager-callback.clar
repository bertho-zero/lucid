;; Test contract: a pox-5 signer manager that calls the pool back from inside `validate-stake!`,
;; which pox-5 invokes in the middle of `register-for-bond` (esbee-bond-staker). It logs what the
;; pool calls its unrecognised rewards at that moment and the answer of `sync-rewards`, then
;; validates the stake whatever the answer.
(impl-trait 'ST000000000000000000002AMW42H.pox-5.signer-manager-trait)
(use-trait signer-manager-trait 'ST000000000000000000002AMW42H.pox-5.signer-manager-trait)
(define-public (register-self (manager <signer-manager-trait>) (signer-key (buff 33)) (auth-id uint) (signer-sig (buff 65)))
  (begin
    (try! (contract-call? 'ST000000000000000000002AMW42H.pox-5 grant-signer-key signer-key current-contract auth-id signer-sig))
    (contract-call? 'ST000000000000000000002AMW42H.pox-5 register-signer manager signer-key)))
(define-public (validate-stake! (staker principal) (first-index uint) (num-indexes uint) (amount-ustx uint) (amount-sats uint) (is-bond bool) (signer-calldata (optional (buff 500))))
  (begin
    (print { a: "callback", unrecognized: (contract-call? .esbee-dao-bond-staker-1 get-unrecognized-rewards),
             sync: (contract-call? .esbee-dao-bond-staker-1 sync-rewards) })
    (ok true)))
