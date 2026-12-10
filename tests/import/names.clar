;; clarity: 2
;; expect: lucid
;; lucid: const ERR_NOT_FOUND = err(404);
;; lucid: const MAX_SUPPLY = 100;
;; lucid: @name("lastId") state last_id: uint = 0;
;; lucid: @name("userData") map user_data: Map<principal, uint>;
;; lucid: @name("getBalance") readonly fn get_balance(who: principal): uint {
;; lucid: @name("newValue") new_value: uint
;; lucid: let block_value = 1;
;; lucid: let contract_value = 2;
;; lucid: return if true { ERR_NOT_FOUND } else { ok(1) };
;; lucid: _memo: Buff<4>?
;; lucid: @name("is-it?") readonly fn is_it(): bool {
;; lucid: // T_atBAR in the original
;; lucid: const T_ATBAR = "n";
(define-constant err-not-found (err u404))
(define-constant MAX_SUPPLY u100)
(define-constant T_atBAR "n")
(define-data-var lastId uint u0)
(define-map userData principal uint)
(define-read-only (getBalance (who principal)) (default-to u0 (map-get? userData who)))
(define-public (set-it (newValue uint)) (begin (var-set lastId newValue) (ok newValue)))
(define-read-only (keyword-binding) (let ((block u1) (contract u2)) (+ block contract)))
(define-read-only (fails) (if true err-not-found (ok u1)))
(define-read-only (ignored (memo_ (optional (buff 4)))) MAX_SUPPLY)
(define-read-only (is-it?) (is-eq (getBalance tx-sender) u0))
(define-read-only (bar) T_atBAR)
