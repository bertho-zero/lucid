;; A counter that code run at deployment calls (Clarity 1): a call that writes, and one that
;; writes then fails, its write undone.
(define-data-var count uint u0)
(define-public (bump)
  (begin
    (asserts! (< (var-get count) u1000) (err u7))
    (var-set count (+ (var-get count) u1))
    (ok (var-get count))))
(define-public (fail)
  (begin
    (var-set count (+ (var-get count) u100))
    (asserts! false (err u8))
    (ok u0)))
(define-read-only (get-count) (var-get count))
