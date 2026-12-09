;; clarity: 2
;; expect: lucid
;; lucid: half(4).is_ok()
;; lucid: .is_err()
;; lucid: let h = half(4)?;
;; lucid: half(3)?;
;; lucid: half(3).err()!
;; lucid: half(3).err() ?? return ERR_BAD
;; lucid: require(1u == 1u, ERR_BAD);
;; lucid: ok(v) =>
;; lucid: err(e) =>
(define-constant ERR_BAD (err u1))
(define-private (half (n uint)) (if (is-eq (mod n u2) u0) (ok (/ n u2)) (err n)))
(define-read-only (results) (list (is-ok (half u4)) (is-err (half u3))))
(define-read-only (oks) (ok u1))
(define-read-only (errs) (err u2))
(define-public (tried) (let ((h (try! (half u4)))) (ok (+ h u1))))
(define-public (tried-err) (begin (try! (half u3)) (ok u0)))
(define-read-only (unwrap-err) (unwrap-err-panic (half u3)))
(define-public (unwrap-err-exit) (ok (unwrap-err! (half u3) ERR_BAD)))
(define-public (asserted) (begin (asserts! (is-eq u1 u1) ERR_BAD) (ok true)))
(define-public (asserted-fails) (begin (asserts! (is-eq u1 u2) ERR_BAD) (ok true)))
(define-read-only (matched) (match (half u4) v (+ v u10) e (* e u100)))
