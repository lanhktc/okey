<p align="center">
  <img src="docs/images/logo.png" width="112" alt="Logo OKey: chữ Ô trắng trên nền xanh">
</p>

# OKey

Bộ gõ tiếng Việt cho Windows 10/11 (64-bit), viết bằng Rust: gõ Telex và VNI, nhẹ, mã nguồn mở, và
chỉ làm những gì bạn cho phép.

> OKey đang trong giai đoạn thử nghiệm, chưa phải bản chính thức. Bạn
> [tải file ZIP để dùng thử](#tải-và-dùng) hoặc [tự dựng từ mã nguồn](#dựng-từ-mã-nguồn).

<p align="center">
  <img src="docs/images/widget.png" width="420" alt="Widget của OKey: hàng trên cùng có ba nút Việt · Telex, Việt · VNI và Tiếng Anh; bên dưới là một dòng ngày dương, ngày âm, giờ và nút Đổi ngày, rồi lưới lối tắt ứng dụng, thư mục, trang web và ô dấu cộng để thêm">
</p>

## Tính năng

- **Gõ tiếng Việt:** Telex và VNI, đặt dấu kiểu cũ (hòa) hoặc kiểu mới (hoà), kiểm tra chính tả, tự
  trả lại phím đã gõ khi không phải từ tiếng Việt, tự viết hoa chữ đầu câu.
- **Bảng mã:** Unicode, hoặc TCVN3 và VNI Windows để gõ tiếp vào tài liệu cũ dùng phông như
  `.VnTime`, `VNI-Times`. Thẻ nhỏ dưới nút nổi cho biết đang dùng Telex, VNI hay bảng mã cũ.
- **Chuyển mã văn bản:** dán đoạn chữ cũ vào, OKey đoán bảng mã rồi đổi giữa Unicode, TCVN3 và VNI
  Windows; bỏ dấu, đổi CHỮ HOA và chữ thường. Đọc được cả Unicode tổ hợp. Mở từ menu ở khay hoặc widget.
- **Gõ tắt:** thêm, tìm, sửa, nhập từ file và xuất ra file.
- **Chuyển Việt/Anh:** bằng phím tắt, biểu tượng ở khay hoặc một lần bấm trên widget; có thể nhớ riêng cho
  từng ứng dụng và tự chuyển sang tiếng Anh khi chơi game toàn màn hình.
- **Nút nổi và widget:** bình thường chỉ là một nút tròn nhỏ. Bấm vào thì mở thành widget, nơi bạn để
  lối tắt ứng dụng, thư mục, tài liệu và trang web: kéo thả vào, hoặc bấm ô **+** để chọn trên máy, rồi
  bấm một lần để mở. Kéo cả hai tới đâu trên màn hình cũng được. **Ctrl + Alt + H** ẩn cả hai khỏi màn
  hình, bấm lần nữa thì hiện lại; tắt phím này được trong Cài đặt.
- **Lịch âm dương:** widget có giờ, ngày dương và ngày âm. Bấm vào ngày để xem lịch cả tháng; bấm
  **Đổi ngày** để tìm ngày âm của một ngày dương hoặc ngược lại, kể cả tháng nhuận. Đây là lịch Việt
  Nam, có những ngày khác lịch Trung Quốc; tra được từ 1968 tới 2100, ngay trên máy.
- **Hẹn giờ:** bấm vào giờ rồi chọn 5, 15, 25 phút hoặc tự nhập tới 600 phút. Hết giờ thì có thông
  báo, tiếng và thẻ "Hết giờ" ở nút nổi, kể cả khi widget đang thu gọn.
- **Bấm giờ:** ở trang Hẹn giờ, chọn **Bấm giờ** để đếm xuôi; tạm dừng, tiếp tục và đặt lại được. Bấm
  **Thêm** để đo tới 5 việc cùng lúc. Vẫn tính khi widget thu gọn.
- **Hai ngôn ngữ giao diện:** tiếng Việt và tiếng Anh.
- **Hai kiểu giao diện:** Mặc định với gam xanh nhạt, hoặc [Bút chì](#giao-diện-bút-chì) với nét vẽ tay
  trên giấy vàng nâu nhạt. Bấm nút hình cọ trên widget để đổi qua lại, hoặc chọn ở Cài đặt, trang Chung.

### Ý nghĩa biểu tượng

Biểu tượng ở khay và nút nổi luôn cho biết cùng một trạng thái:

| Đang gõ tiếng Việt | Đang gõ tiếng Anh | Không gõ được ở cửa sổ này | Không nhận được phím |
|:---:|:---:|:---:|:---:|
| <img src="docs/images/nut-v.png" width="56" alt="Nút nổi chữ V trên nền xanh, bên dưới có thẻ ghi Telex"> | <img src="docs/images/nut-e.png" width="56" alt="Nút nổi chữ E trên nền xám đậm"> | <img src="docs/images/nut-gach.png" width="56" alt="Nút nổi có dấu gạch ngang trên nền xám đậm"> | <img src="docs/images/nut-cham-than.png" width="56" alt="Nút nổi có dấu chấm than trên nền cam"> |

- **Dấu gạch ngang:** thường gặp khi cửa sổ đang mở chạy bằng quyền quản trị, như Task Manager; Windows không
  cho OKey gõ vào đó. Phím vẫn tới ứng dụng, chỉ không có dấu. Sang cửa sổ khác thì biểu tượng tự trở lại.
- **Dấu chấm than:** OKey không gõ được ở mọi cửa sổ. Bấm phải biểu tượng ở khay, chọn **Thử lại**.

Rê chuột lên biểu tượng ở khay để xem lý do.

## Ảnh giao diện

| Lịch tháng | Đổi ngày |
|:---:|:---:|
| <img src="docs/images/lich-thang.png" width="400" alt="Trang lịch tháng 12 năm 2026: mỗi ngày dương có ngày âm nhỏ bên cạnh, hôm nay được tô xanh, bên dưới là hai ô ghi ngày dương và ngày âm đang chọn"> | <img src="docs/images/doi-ngay.png" width="400" alt="Trang Đổi ngày: hàng Dương lịch và hàng Âm lịch, gõ hàng nào thì hàng kia đổi theo, có ô tháng nhuận"> |

| Hẹn giờ | Bấm giờ |
|:---:|:---:|
| <img src="docs/images/hen-gio.png" width="400" alt="Trang Hẹn giờ: hai nút chọn Đếm ngược và Bấm giờ, ba nút 5, 15, 25 phút, một ô tự nhập số phút và nút Bắt đầu"> | <img src="docs/images/bam-gio.png" width="400" alt="Bấm giờ với ba phiên trong danh sách, hai phiên đang chạy, một phiên tạm dừng; bên dưới có các nút Tạm dừng, Đặt lại, Thêm, Xoá"> |

**Cài đặt gõ tiếng Việt**

<img src="docs/images/cai-dat-go-tieng-viet.png" width="680" alt="Trang Gõ tiếng Việt: chọn kiểu gõ, kiểu đặt dấu, bảng mã, kiểm tra chính tả, trả lại phím và tự viết hoa">

**Chuyển mã văn bản**

<img src="docs/images/chuyen-ma.png" width="700" alt="Cửa sổ Chuyển mã: bên trái là đoạn chữ TCVN3 vừa dán, bên phải là kết quả Unicode đọc được, bên dưới có các nút Dán, Bỏ dấu, CHỮ HOA, chữ thường và Chép kết quả">

**Gõ tắt** (tắt sẵn, bạn tự bật; các mục trong ảnh là ví dụ)

<img src="docs/images/cai-dat-go-tat.png" width="680" alt="Trang Gõ tắt: danh sách từ khoá và nội dung, các nút lưu, xoá, nhập từ file, xuất ra file">

### Giao diện Bút chì

| Widget | Lịch tháng |
|:---:|:---:|
| <img src="docs/images/but-chi.png" width="400" alt="Widget theo giao diện Bút chì: nền giấy vàng nâu nhạt, khung và nút viền nét bút chì, nút đang chọn được tô gạch chéo"> | <img src="docs/images/but-chi-lich.png" width="400" alt="Lịch tháng theo giao diện Bút chì: hôm nay được khoanh khung và tô gạch chéo"> |

## Tải và dùng

1. Tải `OKey-<phiên bản>-x64.zip` ở trang [Releases](../../releases), rồi giải nén cả thư mục ra máy.
2. Thoát bộ gõ tiếng Việt khác nếu đang chạy.
3. Mở `okey.exe`. Biểu tượng OKey hiện ở khay hệ thống, cạnh đồng hồ.
4. Bấm **Ctrl + Shift**, hoặc bấm biểu tượng, để chuyển Việt/Anh. Đổi phím này trong Cài đặt, trang
   Chuyển chế độ.

Chương trình chưa có chữ ký số nên lần đầu Windows có thể hiện "Windows protected your PC"; chỉ chạy tiếp
khi file lấy từ trang trên. OKey không cần cài đặt hay quyền quản trị, và bản ZIP giữ dữ liệu trong thư mục
`data` cạnh chương trình.

Từ bản 0.4.0, OKey tự cập nhật được: bấm phải biểu tượng ở khay, chọn **Kiểm tra cập nhật**, xem thay đổi rồi
bấm **Cập nhật**. OKey kiểm chữ ký trước khi thay file. Muốn OKey tự kiểm tra mỗi ngày một lần thì bật ở trang
Quyền & riêng tư; nó chỉ báo, không tự tải. Với bản 0.3.0 trở về trước, hoặc khi muốn làm bằng tay: thoát OKey,
giải nén file ZIP mới đè lên thư mục cũ rồi mở lại. Cách nào thì cài đặt cũng giữ nguyên.

Muốn gỡ thì vào Cài đặt, trang Quyền & riêng tư, bấm nút gỡ OKey, rồi xoá thư mục.

## Dựng từ mã nguồn

Cần Windows 10 hoặc 11 (64-bit), [rustup](https://rustup.rs) và Visual Studio Build Tools (phần C++).
Phiên bản Rust đã ghim trong [`rust-toolchain.toml`](rust-toolchain.toml), rustup tự tải đúng bản.

```powershell
git clone https://github.com/lanhktc/okey.git
cd okey
cargo build --release -p okey -p okey-net
```

Chương trình nằm ở `target\release\okey.exe`. Bản tự dựng để dữ liệu trong `%LOCALAPPDATA%\OKey`; muốn lưu
ngay cạnh chương trình, trong thư mục `data`, thì đặt một file trống tên `okey.portable` cạnh `okey.exe`.

Chạy test (cần [`cargo-nextest`](https://nexte.st)):

```powershell
cargo nextest run --workspace
```

## Riêng tư

Bộ gõ nào cũng nhận được phím bạn gõ, nên OKey nói rõ mình làm gì:

- Phím gõ chỉ nằm trong bộ nhớ cho tới hết từ, không ghi ra đĩa và không gửi đi đâu.
- Không theo dõi clipboard. OKey chỉ đọc clipboard khi bạn dán và chỉ ghi khi bạn chép. Cửa sổ Chuyển
  mã chạy ở tiến trình riêng, và văn bản trong đó không được lưu hay gửi đi đâu.
- Không thống kê, không theo dõi, không cần tài khoản.
- Khởi động cùng Windows và tự kiểm tra cập nhật đều **tắt sẵn**. OKey hỏi ở lần chạy đầu và nói rõ
  từng việc; bạn đổi ý lúc nào cũng được.
- Toàn bộ mã kết nối mạng nằm ở chương trình riêng `okey-net.exe`. Xoá file đó thì OKey không ra mạng
  được nữa, mọi thứ khác vẫn chạy.
- Nếu OKey bị lỗi, lần mở sau bạn được xem toàn bộ báo lỗi. Báo lỗi không có chữ bạn gõ, chỉ lưu ra
  file khi bạn bấm và không được gửi đi đâu.
- Dữ liệu là các file văn bản trên máy bạn, và có nhật ký cho biết OKey đã làm gì.

| Lần chạy đầu | Trang Quyền & riêng tư |
|:---:|:---:|
| <img src="docs/images/lan-dau.png" width="400" alt="Cửa sổ lần chạy đầu: hai quyền đều chưa chọn, mỗi quyền ghi làm gì, khi nào, gửi gì và tắt ở đâu"> | <img src="docs/images/cai-dat-quyen.png" width="440" alt="Trang Quyền và riêng tư: hai quyền đang tắt, danh sách những việc OKey không làm, nhật ký hoạt động và nút gỡ OKey"> |

Đọc toàn văn trong ứng dụng: Cài đặt → Quyền & riêng tư → Chính sách riêng tư.

## Nhẹ tới đâu

Đo trên một máy Windows 11 (Ryzen 7 5800H), tháng 12/2026; máy khác có thể khác.

| | |
|---|---|
| Dung lượng chương trình | 1,47 MB, thêm 0,22 MB của `okey-net.exe` |
| Thời gian khởi động (trung vị) | 24–36 ms |
| Bộ nhớ riêng | 6–7 MB |
| Gõ đúng trên thanh địa chỉ Chrome, Edge (có gợi ý) | 50/50 lần mỗi trình duyệt |

## Giới hạn

- Khi gõ, chưa có VIQR và Unicode tổ hợp.
- Gõ bằng TCVN3 hay VNI Windows thì chữ chỉ hiện đúng với phông tương ứng, như `.VnTime`, `VNI-Times`.
  Một số ô soạn thảo không hiện chữ "ư" của TCVN3, vì mã của nó trùng với dấu nối mềm; nội dung vẫn đúng.
- Chuyển mã chỉ làm với chữ thuần, tối đa 1 triệu ký tự mỗi lần: không giữ phông, màu và định dạng, và
  không đổi được cả file Word hay Excel.
- Hẹn giờ và bấm giờ không được lưu: thoát OKey thì mất (đang chạy thì OKey hỏi lại trước khi thoát).
- Không gõ được vào ứng dụng chạy quyền quản trị (biểu tượng thành dấu gạch ngang), trừ khi bạn tự chạy
  OKey bằng quyền quản trị.
- OKey không nhận ra ô mật khẩu bên trong Remote Desktop và ở dấu nhắc của cửa sổ dòng lệnh. Hãy
  chuyển sang tiếng Anh trước khi gõ mật khẩu ở đó.
- Chưa kiểm trên Windows 10, và chưa kiểm với Word, Excel, Outlook, Teams, Zalo, Slack, Messenger.
- Bản 0.3.0 trở về trước chưa tự cập nhật được.

## Báo lỗi và góp ý

Mở một mục ở trang [Issues](../../issues). Bạn ghi giúp phiên bản Windows, ứng dụng đang gõ, các phím đã
bấm và chữ hiện ra. Trang đó ai cũng đọc được, nên đừng đưa mật khẩu hay nội dung riêng tư.

## Cấu trúc mã

| Thư mục | Việc |
|---|---|
| `crates/typing-engine` | Quy tắc gõ tiếng Việt, không đụng tới hệ điều hành |
| `crates/text-tools` | Chuyển mã văn bản, bỏ dấu, đổi hoa thường; không đụng tới hệ điều hành |
| `crates/lunar-calendar` | Ngày âm Việt Nam 1968–2100, tra từ bảng dựng sẵn; không đụng tới hệ điều hành |
| `crates/windows-input-integration` | Nhận phím và đưa chữ vào ứng dụng trên Windows |
| `crates/desktop-shell` | Khay hệ thống, nút nổi, widget (lịch, đổi ngày, hẹn giờ, bấm giờ), cửa sổ cài đặt và Chuyển mã |
| `crates/privacy-permissions` | Quyền, nhật ký hoạt động, chính sách riêng tư |
| `crates/software-update` | Kiểm chữ ký, đổi bản, quay về bản cũ |
| `crates/okey-net` | Chương trình kết nối mạng, tách riêng |
| `crates/ads-licensing` | Nội dung nhà tài trợ, danh mục đang để trống |
| `crates/okey` | Ghép các phần thành `okey.exe` |

## Nguồn gốc mã

Bộ gõ được viết mới hoàn toàn (clean-room), không dùng, sao chép hay chuyển ngữ mã nguồn của bộ gõ
nào khác.

## Nội dung nhà tài trợ

OKey không có quảng cáo hay nội dung nhà tài trợ. Mã nguồn có chỗ dành cho phần này, với danh mục đang
để trống: nếu có, nội dung sẽ nằm sẵn trong chương trình, chỉ hiện trong cửa sổ của OKey, không kết nối
mạng và không theo dõi.

## Giấy phép

Copyright (C) 2026 Các tác giả OKey

Chương trình này là phần mềm tự do: bạn có thể phân phối lại và/hoặc sửa đổi nó theo các điều
khoản của Giấy phép Công cộng GNU (GNU General Public License) do Quỹ Phần mềm Tự do công bố,
phiên bản 3 của Giấy phép, hoặc (tuỳ chọn) bất kỳ phiên bản nào sau đó.

Chương trình được phân phối với hy vọng sẽ hữu ích, nhưng KHÔNG CÓ BẤT KỲ BẢO ĐẢM NÀO; thậm chí
không có bảo đảm ngầm định về KHẢ NĂNG THƯƠNG MẠI hay PHÙ HỢP VỚI MỘT MỤC ĐÍCH CỤ THỂ. Xem toàn
văn giấy phép (tiếng Anh, bản có giá trị pháp lý) trong file [`LICENSE`](LICENSE).

SPDX: `GPL-3.0-or-later`
