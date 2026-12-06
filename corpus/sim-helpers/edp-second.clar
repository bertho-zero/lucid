(impl-trait .proposal-trait.proposal-trait)
(define-public (execute (sender principal)) (begin (print { second: sender, as: tx-sender }) (ok true)))
