;; Test contract: a pox-5 signer manager that validates every stake and logs it, so that its code hash differs from bond-manager-a (esbee-bond-staker).
(impl-trait 'ST000000000000000000002AMW42H.pox-5.signer-manager-trait)
(use-trait signer-manager-trait 'ST000000000000000000002AMW42H.pox-5.signer-manager-trait)
(define-public (register-self (manager <signer-manager-trait>) (signer-key (buff 33)) (auth-id uint) (signer-sig (buff 65)))
  (begin
    (try! (contract-call? 'ST000000000000000000002AMW42H.pox-5 grant-signer-key signer-key current-contract auth-id signer-sig))
    (contract-call? 'ST000000000000000000002AMW42H.pox-5 register-signer manager signer-key)))
(define-public (validate-stake! (staker principal) (first-index uint) (num-indexes uint) (amount-ustx uint) (amount-sats uint) (is-bond bool) (signer-calldata (optional (buff 500))))
  (begin (print { a: "validate-stake", staker: staker, amount-sats: amount-sats }) (ok true)))
