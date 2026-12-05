# PRPs (feature plans)

Mỗi feature có một file `PRPs/<feature>.md`, viết từ `docs/PRD.md` +
`docs/DESIGN.md`, phạm vi lấy theo nhóm feature đề xuất trong `docs/FEATURES.md`, và **được owner duyệt trước khi code**.

## Quy trình

1. Viết PRP (copy template bên dưới), mở PR chỉ chứa PRP hoặc kèm trong PR
   feature ở trạng thái draft.
2. Owner review, chốt phạm vi.
3. Implement theo PRP; lệch khỏi plan thì cập nhật PRP trong cùng PR.
4. Khi merge, cập nhật `Status` trong PRP và mục Status của `CLAUDE.md`.

## Template

```markdown
# PRP: <tên feature>

Status: draft | approved | done
PRD ref: <mục trong PRD>
Features: <ID trong docs/FEATURES.md, vd. ICS-0, ICS-1>

## Mục tiêu
## Phạm vi / ngoài phạm vi
## Thiết kế (crate, module, Message/State mới, UI)
## Các bước triển khai
## Kiểm thử (unit, với Radicale local, thủ công trên Windows)
## Rủi ro / câu hỏi mở
```
