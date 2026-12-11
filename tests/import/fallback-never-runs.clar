;; clarity: 2
;; expect: clarity `var-set` gives `true`, so an exit or a branch never runs; left out, the function would publish another type
;; lucid: (if (var-set message u"hi") (ok (var-get message)) (err u9))
;; lucid: (asserts! (var-set n u1) (err u3))
;; lucid: (asserts! (var-set n u2) (err "too long to say"))
;; lucid: public fn checked(): Result<uint, uint> { require(n < 10, err(1));
;; lucid: n = 3; return ok(n);
(define-data-var message (string-utf8 20) u"")
(define-data-var n uint u0)

;; What never runs gives each of these its type: its only error, or a longer one.
(define-public (set-message)
  (if (var-set message u"hi") (ok (var-get message)) (err u9)))
(define-public (set-n)
  (begin
    (asserts! (var-set n u1) (err u3))
    (ok (var-get n))))
(define-public (set-n-said)
  (begin
    (asserts! (> (var-get n) u0) (err "no"))
    (asserts! (var-set n u2) (err "too long to say"))
    (ok (var-get n))))
;; Another exit gives this one its type.
(define-public (checked)
  (begin
    (asserts! (< (var-get n) u10) (err u1))
    (asserts! (var-set n u3) (err u2))
    (ok (var-get n))))

(define-read-only (get-message) (var-get message))
