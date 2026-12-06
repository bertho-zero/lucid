(define-trait price-source ((price (uint) (response uint uint))))
(define-read-only (price (id uint)) (ok id))
