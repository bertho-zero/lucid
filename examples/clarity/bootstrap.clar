(impl-trait .dao.proposal-trait)

(define-public (execute (sender principal))
  (begin
    (try! (contract-call? .dao set-extension .council true))
    (contract-call? .council set-member sender true)))

