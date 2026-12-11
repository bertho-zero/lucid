;; clarity: 2
;; expect: lucid
;; lucid: if c { require(n < 10, ERR_LIMIT); }
;; lucid: if gated && c && k > 0 { bump(k)?; print(steps[k]!); } c && positive(k)?;
;; lucid: return ok(if master.is_none() { master = some(who); true } else { false });
;; lucid: let done = if prev? && entries[who].is_some() { require(entries.delete(who), ERR_LIMIT); bump(k)?; print(steps[k]!); true } else { false };
;; lucid: let condition = if k > 0 { let p = bump(k)?; p > 12 } else { false }; if condition {
;; lucid: n = 20; gated = false; entries[tx.sender] = false; n = 21; return ok(true);
;; lucid: init { // Run at deployment. if gated { n = 1; } }
(define-constant ERR_LIMIT (err u1))
(define-data-var gated bool true)
(define-data-var n uint u0)
(define-data-var master (optional principal) none)
(define-data-var steps (list 4 uint) (list u1 u2))
(define-map entries principal bool)

;; Run at deployment.
(and (var-get gated) (var-set n u1))

(define-private (bump (k uint))
  (begin
    (asserts! (< k u5) ERR_LIMIT)
    (var-set n (+ (var-get n) k))
    (ok (var-get n))))
(define-private (positive (k uint))
  (begin
    (asserts! (< k u6) ERR_LIMIT)
    (ok (> k u0))))

;; Its value dropped: the statements run when the operands before them hold, and `and` stops at
;; the first `false`.
(define-private (guarded (c bool) (k uint))
  (begin
    (and c (asserts! (< (var-get n) u10) ERR_LIMIT))
    (and (var-get gated) c (> k u0)
      (begin
        (try! (bump k))
        (print (unwrap-panic (element-at? (var-get steps) k)))
        true))
    (and c (try! (positive k)))
    (ok (var-get n))))
;; Each call sets the state it reads: the functions are called in the order of their names.
(define-private (from (open bool) (start uint))
  (begin (var-set gated open) (var-set n start) true))
(define-public (guarded-off) (begin (from true u0) (guarded false u1)))
(define-public (guarded-closed) (begin (from false u0) (guarded true u1)))
(define-public (guarded-on) (begin (from true u0) (guarded true u1)))
(define-public (guarded-zero) (begin (from true u0) (guarded true u0)))
(define-public (guarded-failing) (begin (from true u0) (guarded true u7)))
(define-public (guarded-aborting) (begin (from true u0) (guarded true u3)))
(define-public (guarded-full) (begin (from true u10) (guarded true u1)))

;; Its value read: `false` when an operand before the last is.
(define-private (set-master (who principal))
  (ok (and (is-none (var-get master)) (var-set master (some who)))))
(define-public (master-free) (begin (var-set master none) (set-master tx-sender)))
(define-public (master-taken) (begin (var-set master (some tx-sender)) (set-master tx-sender)))

(define-private (removed (prev (response bool uint)) (who principal) (k uint))
  (let ((done (and (try! prev) (is-some (map-get? entries who))
                (begin
                  (asserts! (map-delete entries who) ERR_LIMIT)
                  (try! (bump k))
                  (print (unwrap-panic (element-at? (var-get steps) k)))
                  true))))
    (ok done)))
(define-public (removed-error) (removed (err u9) tx-sender u1))
(define-public (removed-false) (removed (ok false) tx-sender u1))
(define-public (removed-absent) (begin (map-delete entries tx-sender) (removed (ok true) tx-sender u1)))
(define-public (removed-present) (begin (map-set entries tx-sender true) (removed (ok true) tx-sender u1)))
(define-public (removed-failing) (begin (map-set entries tx-sender true) (removed (ok true) tx-sender u7)))
(define-public (removed-aborting) (begin (map-set entries tx-sender true) (removed (ok true) tx-sender u3)))

;; The test of an `if`.
(define-private (walk (k uint))
  (if (and (> k u0) (let ((p (try! (bump k)))) (> p u12)))
    (ok u1)
    (ok u2)))
(define-public (walk-zero) (walk u0))
(define-public (walk-low) (begin (var-set n u0) (walk u1)))
(define-public (walk-high) (begin (var-set n u10) (walk u4)))
(define-public (walk-failing) (walk u6))

;; Assignments only, which all give `true`.
(define-public (set-all)
  (ok (and (and (var-set n u20) (var-set gated false)) (and (map-set entries tx-sender false) (var-set n u21)))))

(define-read-only (get-n) (var-get n))
