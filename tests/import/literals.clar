;; clarity: 2
;; expect: lucid
;; lucid: const UNUSED = 5u;
;; lucid: state total: uint = 0;
;; lucid: return 340282366920938463463374607431768211455u;
;; lucid: return -5;
;; lucid: return total + 1;
(define-constant UNUSED u5)
(define-data-var total uint u0)
(define-read-only (big) u340282366920938463463374607431768211455)
(define-read-only (signed) -5)
(define-read-only (next) (+ (var-get total) u1))
