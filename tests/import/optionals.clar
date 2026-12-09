;; clarity: 2
;; expect: lucid
;; lucid: some(1)
;; lucid: .is_some()
;; lucid: .is_none()
;; lucid: [1][3] ?? 7
;; lucid: clarity::default_to(fallback(), [1u][3u])
;; lucid: ?? return ERR_NONE
;; lucid: some(3u)!
;; lucid: some(xs[0]? + 1)
;; lucid: some(v) =>
(define-constant ERR_NONE (err u404))
(define-private (fallback) u9)
(define-read-only (somes) (list (some u1) none))
(define-read-only (checks) (list (is-some (some u1)) (is-none (some u1))))
(define-read-only (defaults) (default-to u7 (element-at? (list u1) u3)))
;; A default that is a call: `default-to` evaluates it first, as Clarity does.
(define-read-only (default-call) (default-to (fallback) (element-at? (list u1) u3)))
(define-public (unwrapped) (ok (unwrap! (element-at? (list u1) u0) ERR_NONE)))
(define-public (unwrapped-none) (ok (unwrap! (element-at? (list u1) u4) ERR_NONE)))
(define-read-only (forced) (unwrap-panic (some u3)))
(define-private (first-of (xs (list 3 uint))) (some (+ (try! (element-at? xs u0)) u1)))
(define-read-only (tried) (list (first-of (list u1 u2)) (first-of (list))))
(define-read-only (matched) (match (element-at? (list u5) u0) v (+ v u1) u0))
