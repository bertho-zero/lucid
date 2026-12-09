;; clarity: 2
;; expect: lucid
;; lucid: const LIMIT = 10;
;; lucid: const CONTRACT_OWNER = tx.sender;
;; lucid: state total: uint = 0;
;; lucid: map balances: Map<principal, uint>;
;; lucid: map entries: Map<{ id: uint }, { value: uint, note: Ascii<5>? }>;
;; lucid: total += 5;
;; lucid: balances[tx.sender] = total;
;; lucid: entries.insert({ id: 1 }, { value: 1, note: none })
;; lucid: entries.delete({ id: 1 })
;; lucid: balances[tx.sender] = 3;
;; lucid: entries[{ id: 1 }]
;; lucid: label = "next";
(define-constant LIMIT u10)
(define-constant contract-owner tx-sender)
(define-data-var total uint u0)
(define-data-var label (string-ascii 10) "start")
(define-map balances principal uint)
(define-map entries { id: uint } { value: uint, note: (optional (string-ascii 5)) })
(define-public (store)
  (begin
    (var-set total (+ (var-get total) u5))
    (map-set balances tx-sender (var-get total))
    (ok (var-get total))))
(define-public (insert) (ok (list (map-insert entries { id: u1 } { value: u1, note: none }) (map-insert entries { id: u1 } { value: u2, note: none }))))
(define-public (remove) (ok (list (map-delete entries { id: u1 }) (map-delete entries { id: u9 }))))
(define-public (set-value) (ok (map-set balances tx-sender u3)))
(define-read-only (read) { total: (var-get total), mine: (map-get? balances tx-sender), entry: (map-get? entries { id: u1 }), owner: (is-eq contract-owner tx-sender), label: (var-get label), limit: LIMIT })
(define-public (relabel) (ok (var-set label "next")))
