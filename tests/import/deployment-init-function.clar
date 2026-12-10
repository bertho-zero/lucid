;; clarity: 2
;; expect: lucid
;; lucid: public fn init(): Result<uint, uint> {
;; lucid: init { let _ = init(); init()?; }
;; A function named `init`, called at deployment (Clarity 2): `init` is a word of Lucid only at
;; the start of a declaration, before `{`.
(define-data-var calls uint u0)
(define-public (init)
  (begin
    (asserts! (< (var-get calls) u5) (err u1))
    (var-set calls (+ (var-get calls) u1))
    (ok (var-get calls))))
(init)
(try! (init))
(define-read-only (get-calls) (var-get calls))
