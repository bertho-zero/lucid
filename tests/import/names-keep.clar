;; clarity: 2
;; expect: lucid
;; keep-names
;; lucid: @name("err-not-found") const ERR_NOT_FOUND = err(404);
;; lucid: const MAX_SUPPLY = 100;
(define-constant err-not-found (err u404))
(define-constant MAX_SUPPLY u100)
(define-read-only (fails) (if true err-not-found (ok MAX_SUPPLY)))
