(impl-trait .dao-traits.upgradable)

(use-trait ProposalScript .dao-traits.proposal-script)

(define-constant DEPLOYER tx-sender)

(define-constant ERR_AUTH (err u200001))

(define-constant ERR_INIT (err u200002))

(define-data-var impl (optional principal) none)

(define-private (check-impl-auth)
  (begin
    (asserts! (is-eq (some contract-caller) (var-get impl)) ERR_AUTH)
    (ok true)))

(define-read-only (get-impl)
  (ok (var-get impl)))

(define-public (set-impl (new-impl principal))
  (begin
    (try! (check-impl-auth))
    (var-set impl (some new-impl))
    (ok true)))

(define-public (init (new-impl principal))
  (begin
    (asserts! (is-eq contract-caller DEPLOYER) ERR_INIT)
    (asserts! (is-none (var-get impl)) ERR_INIT)
    (var-set impl (some new-impl))
    (ok true)))

(define-public (execute-proposal (script <ProposalScript>))
  (begin
    (try! (check-impl-auth))
    (try! (as-contract? ((with-all-assets-unsafe))
        (try! (contract-call? script execute))
        true))
    (ok true)))

