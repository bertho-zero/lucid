;; clarity: 2
;; expect: lucid
;; migration: written `admins =`, without the assertion: `var-set` gives `true`, so it never fails
;; migration: written `removing =`, without the assertion
;; migration: written `message =` then `a`: `var-set` gives `true`, so `b` never runs
;; lucid: require(tx.sender == OWNER, ERR_AUTH);
;; lucid: admins = admins.append(tx.sender).as_max_len(5)!; return ok(admins.len());
;; lucid: removing = some(tx.sender);
;; lucid: message = m; return ok(message);
;; lucid: let old = alloc; alloc = if old >= amount { old - amount } else { 0 };
(define-constant OWNER tx-sender)
(define-constant ERR_AUTH (err u401))
(define-data-var admins (list 5 principal) (list))
(define-data-var removing (optional principal) none)
(define-data-var message (string-utf8 20) u"")
(define-data-var alloc uint u10)

(define-private (kept (p principal)) (not (is-eq (some p) (var-get removing))))

;; `var-set` gives `true`: these assertions never fail, another one gives the type of the error.
(define-public (add-admin)
  (begin
    (asserts! (is-eq tx-sender OWNER) ERR_AUTH)
    (asserts! (var-set admins (unwrap-panic (as-max-len? (append (var-get admins) tx-sender) u5))) ERR_AUTH)
    (ok (len (var-get admins)))))
(define-private (remove-admin)
  (begin
    (asserts! (is-some (index-of (var-get admins) tx-sender)) ERR_AUTH)
    (asserts! (var-set removing (some tx-sender)) ERR_AUTH)
    (asserts! (var-set admins (filter kept (var-get admins))) ERR_AUTH)
    (ok (len (var-get admins)))))
(define-public (remove-admitted) (begin (var-set admins (list OWNER tx-sender)) (remove-admin)))
(define-public (remove-unknown) (begin (var-set admins (list)) (remove-admin)))

;; The branch `b` never runs; the assertion gives the type of the error.
(define-private (set-message (m (string-utf8 20)))
  (begin
    (asserts! (> (len m) u0) ERR_AUTH)
    (if (var-set message m) (ok (var-get message)) (err u9))))
(define-public (message-set) (set-message u"hello"))
(define-public (message-empty) (set-message u""))

;; A `let` as the value of an assignment.
(define-private (deallocate (amount uint))
  (begin
    (var-set alloc (let ((old (var-get alloc))) (if (>= old amount) (- old amount) u0)))
    (ok (var-get alloc))))
(define-public (deallocate-some) (begin (var-set alloc u10) (deallocate u3)))
(define-public (deallocate-all) (begin (var-set alloc u10) (deallocate u100)))

(define-read-only (get-message) (var-get message))
