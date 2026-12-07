;; Reference written by hand: the program of Flow.luc in idiomatic Clarity (tests/flow.mjs).
(define-constant ERR_DENIED (err u401))
(define-constant ERR_LOW (err u402))
(define-constant ERR_HIGH (err u403))
(define-data-var log uint u0)
(define-data-var count uint u0)
(define-map ledger uint uint)

(define-read-only (snapshot) {log: (var-get log), count: (var-get count)})
(define-public (put (k uint) (v uint)) (begin (map-set ledger k v) (ok true)))
(define-public (fund (amount uint)) (stx-transfer? amount tx-sender current-contract))
(define-public (reset) (begin (var-set log u0) (var-set count u0) (ok true)))

(define-public (nested (a uint))
  (begin
    (var-set log u1)
    (if (> a u1)
      (begin
        (asserts! (<= a u5) (err a))
        (asserts! (not (is-eq a u4)) (ok u40))
        (var-set count (+ (var-get count) a)))
      true)
    (var-set log u2)
    (ok a)))

(define-public (guarded (a uint) (c bool))
  (begin
    (and c
      (begin
        (asserts! (<= a u10) (begin (var-set log a) (print a) (ok a)))
        (var-set count (+ (var-get count) u1))))
    (ok u0)))

(define-public (lookup (k uint))
  (begin
    (var-set log k)
    (match (map-get? ledger k)
      v (begin (var-set count (+ (var-get count) v)) (ok v))
      (begin (var-set log u0) (ok u0)))))

(define-public (lookup-in (k uint) (c bool))
  (begin
    (var-set log u9)
    (if c
      (match (map-get? ledger k)
        v (begin (print v) (asserts! false (err v)))
        (var-set log k))
      true)
    (ok (var-get log))))

(define-public (describe (o (optional uint)) (p (optional uint)) (c bool))
  (begin
    (match o
      v (begin (print v) true)
      (match p
        w (begin (print (+ w u100)) true)
        (begin (print (if c 1000 0)) true)))
    (ok u1)))

(define-public (settle (r (response uint uint)))
  (begin
    (var-set log (default-to u0 (match r v (some v) e none)))
    (match r v (ok (var-get log)) e (err (+ e u1000)))))

(define-read-only (value-of (o (optional uint)) (r (response uint uint)))
  (+ (default-to u7 o)
     (match r w w e (match o v (+ v u1) u0))))

(define-public (authorize (manager (optional principal)) (owner principal))
  (begin
    (asserts! (is-eq tx-sender (default-to owner manager)) ERR_DENIED)
    (var-set count (+ (var-get count) u1))
    (ok true)))

(define-public (record (o (optional uint)))
  (begin
    (match o v (var-set log v) (var-set count (+ (var-get count) u1)))
    (match o v (begin (print v) true) (var-set log u5))
    (ok (var-get log))))

(define-public (classify (o (optional uint)))
  (begin
    (var-set log u3)
    (match o
      v (if (> v u10) (err v) (ok v))
      (ok u0))))

(define-public (relay (r (response uint uint)))
  (match r
    v (begin (var-set log v) (ok v))
    e (begin (var-set count (+ (var-get count) u1)) (ok (var-get count)))))

(define-public (branch (c bool) (d bool))
  (begin
    (var-set log u5)
    (asserts! (not c) (err u1))
    (and d (var-set count (+ (var-get count) u10)))
    (if d
      (begin (var-set log u7) (ok (var-get log)))
      (begin (var-set log u6) (ok u6)))))

(define-public (otherwise (a uint) (c bool))
  (begin
    (if c
      (begin
        (asserts! (> a u3) (begin (var-set log a) (err a)))
        (var-set count (+ (var-get count) a))
        (var-set count (+ (var-get count) u1)))
      true)
    (ok (var-get count))))

(define-public (pick (a uint) (c bool))
  (if c
    (begin
      (var-set count (+ (var-get count) u1))
      (if (is-eq a u0) (ok u100) (if (is-eq a u1) (err u101) (ok u102))))
    (begin (var-set log a) (ok a))))

(define-public (pay-out (amount uint) (to principal))
  (as-contract? ((with-stx amount))
    (asserts! (> amount u0) ERR_LOW)
    (asserts! (<= amount u1000) (begin (var-set log amount) ERR_HIGH))
    (try! (stx-transfer? amount current-contract to))))

(define-public (pay-capped (amount uint) (cap uint) (to principal))
  (let ((paid (as-contract? ((with-stx cap))
                (try! (stx-transfer? amount current-contract to))
                (asserts! (<= amount u5) (begin (var-set log amount) (ok u99)))
                amount)))
    (var-set log u1)
    (match paid v (ok v) i (ok (+ u1000 i)))))

(define-public (ladder (a uint))
  (begin
    (asserts! (not (is-eq a u1)) (ok u1))
    (asserts! (not (is-eq a u2)) (ok u2))
    (asserts! (not (is-eq a u3)) (ok u3))
    (asserts! (not (is-eq a u4)) (ok u4))
    (asserts! (not (is-eq a u5)) (ok u5))
    (asserts! (not (is-eq a u6)) (ok u6))
    (asserts! (not (is-eq a u7)) (ok u7))
    (asserts! (not (is-eq a u8)) (ok u8))
    (asserts! (not (is-eq a u9)) (ok u9))
    (asserts! (not (is-eq a u10)) (ok u10))
    (asserts! (not (is-eq a u11)) (ok u11))
    (asserts! (not (is-eq a u12)) (ok u12))
    (asserts! (not (is-eq a u13)) (ok u13))
    (asserts! (not (is-eq a u14)) (ok u14))
    (asserts! (not (is-eq a u15)) (ok u15))
    (asserts! (not (is-eq a u16)) (ok u16))
    (asserts! (not (is-eq a u17)) (ok u17))
    (asserts! (not (is-eq a u18)) (ok u18))
    (asserts! (not (is-eq a u19)) (ok u19))
    (asserts! (not (is-eq a u20)) (ok u20))
    (asserts! (not (is-eq a u21)) (ok u21))
    (asserts! (not (is-eq a u22)) (ok u22))
    (asserts! (not (is-eq a u23)) (ok u23))
    (asserts! (not (is-eq a u24)) (ok u24))
    (asserts! (not (is-eq a u25)) (ok u25))
    (asserts! (not (is-eq a u26)) (ok u26))
    (asserts! (not (is-eq a u27)) (ok u27))
    (asserts! (not (is-eq a u28)) (ok u28))
    (asserts! (not (is-eq a u29)) (ok u29))
    (asserts! (not (is-eq a u30)) (ok u30))
    (asserts! (not (is-eq a u31)) (ok u31))
    (asserts! (not (is-eq a u32)) (ok u32))
    (asserts! (not (is-eq a u33)) (ok u33))
    (asserts! (not (is-eq a u34)) (ok u34))
    (asserts! (not (is-eq a u35)) (ok u35))
    (asserts! (not (is-eq a u36)) (ok u36))
    (asserts! (not (is-eq a u37)) (ok u37))
    (asserts! (not (is-eq a u38)) (ok u38))
    (asserts! (not (is-eq a u39)) (ok u39))
    (asserts! (not (is-eq a u40)) (ok u40))
    (ok u0)))

(define-public (nest (a uint))
  (begin
    (if (> a u0) (begin (if (> a u1) (begin (if (> a u2) (begin (if (> a u3) (begin (if (> a u4) (begin (if (> a u5) (begin (if (> a u6) (begin (if (> a u7) (begin (if (> a u8) (begin (if (> a u9) (begin (if (> a u10) (begin (if (> a u11) (begin (if (> a u12) (begin (if (> a u13) (begin (if (> a u14) (begin (asserts! (<= a u15) (err a)) (var-set count (+ (var-get count) u1)) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true) true)
    (ok a)))

;; A statement `if` around `x?;`: the general form, `(begin (try! x) true)`, which Lucid 0.13
;; wrote; Lucid 0.14 writes `(if c (try! x) k)` (E8).
(define-private (tally (a uint))
  (begin (asserts! (< a u50) (err a)) (var-set count (+ (var-get count) a)) (ok (> a u10))))
(define-private (doubled (a uint))
  (begin (asserts! (< a u40) (err (+ a u1000))) (var-set log a) (ok (* a u2))))
(define-private (signed (a uint))
  (begin (asserts! (< a u30) (err (+ a u2000))) (var-set count (+ (var-get count) u1)) (ok -1)))
(define-private (found (a uint))
  (begin (asserts! (< a u20) (err (+ a u3000))) (var-set log (+ (var-get log) u1)) (ok (map-get? ledger a))))
(define-public (tried (a uint) (c bool))
  (begin
    (if c (begin (try! (tally a)) true) true)
    (if (> a u2) (begin (try! (doubled a)) true) true)
    (if (not c) (begin (try! (signed a)) true) true)
    (if (> a u4) (begin (try! (found a)) true) true)
    (if c true (begin (try! (tally (+ a u1))) true))
    (ok (var-get count))))
(define-read-only (present (o (optional uint)) (c bool))
  (begin (if c (begin (try! o) true) true) (some u1)))

(define-public (forced (o (optional uint))) (ok (unwrap-panic o)))
