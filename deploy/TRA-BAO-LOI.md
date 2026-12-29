# Tra vị trí trong báo lỗi

Báo lỗi do Windows dừng OKey chỉ có vị trí, không có dòng mã:

```
Báo lỗi của OKey
Phiên bản OKey: 0.1.0
Loại lỗi: bị Windows dừng, mã C0000005
Chỗ lỗi: okey.exe+1A2B
```

Đổi ra hàm và dòng mã, chạy ở thư mục gốc của dự án:

```powershell
deploy\find-place.ps1 okey.exe+1A2B 0.1.0
```

- Cần file `dist\OKey-0.1.0-symbols.zip` do `deploy\package.ps1` tạo cùng lúc với bản đó. File nằm chỗ khác thì thêm `-Symbols <đường dẫn>`.
- Dựng lại từ cùng mã nguồn **không** dùng thay được: vị trí trong file mới có thể khác. Có `okey.exe` của người báo lỗi thì thêm `-Program <okey.exe>` để kiểm đúng file.
- Xem mã đúng phiên bản: `git show <commit của bản đó>:<đường dẫn>`.

## Đọc kết quả
- Mỗi mục gồm dòng mã, rồi tên hàm. Mục đầu là hàm trong cùng; các mục dưới là những hàm chứa nó, do trình biên dịch gộp lại. **Không phải** toàn bộ chuỗi gọi hàm: báo lỗi không ghi ngăn xếp.
- Mục đầu thuộc thư viện (`/rustc/...`, `cargo\...`) thì xem dòng `crates\...` đầu tiên bên dưới. Số dòng trong thư viện có thể lệch.
- `?` là chỗ không có số dòng, thường là phần của Windows hay thư viện C.

## Khi không tra được
- Mã `C00000FD` (tràn ngăn xếp) mà ra `__chkstk`: đó là hàm kiểm ngăn xếp của Windows, được gọi khi một hàm có biến lớn. Bản đồ không cho biết hàm nào gọi nó; tìm hàm tự gọi lại mình có biến lớn.
- `ngoài okey.exe`: lỗi xảy ra trong thư viện của Windows, bản đồ này không có.
- Chỗ lỗi dạng `crates\...\ten_file.rs, dòng 12`: đã là dòng mã, không cần tra.
