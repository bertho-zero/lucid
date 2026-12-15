;; A price feed: the price of one unit, which anyone sets here.
(define-data-var price uint u100)

(define-read-only (get-price)
  (var-get price))

(define-public (set-price (value uint))
  (begin
    (var-set price value)
    (ok true)))
