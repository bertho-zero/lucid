;; Test contract: a commission that logs the call and takes nothing.
(impl-trait .commission-trait.commission)
(define-public (pay (id uint) (price uint))
  (begin (print { a: "pay", id: id, price: price }) (ok true)))
