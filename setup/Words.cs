using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text.RegularExpressions;

namespace Aether {
 /// The installer in English. Translated where it is shown, so what is written down for
 /// the way back is the same in every language.
 static class Words {
    public static bool English;
    /// The same rule as in Aether: the choice of the person, then the language that was
    /// there before there was a choice, then the one of Windows.
    public static void Begin(){
        English=CultureInfo.CurrentUICulture.TwoLetterISOLanguageName!="vi";
        try{
            string own=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"AetherSmoke");
            string kept=Path.Combine(own,"language.txt");
            string word=File.Exists(kept)?File.ReadAllText(kept).Trim():"";
            if(word=="en"||word=="vi")English=word=="en";
            else if(File.Exists(Path.Combine(own,"desktop-v1.json")))English=false;
        }catch(IOException){}catch(UnauthorizedAccessException){}
    }
    public static string Say(string text){
        if(!English||string.IsNullOrEmpty(text))return text;
        return string.Join("\r\n",text.Split(new[]{"\r\n"},StringSplitOptions.None).Select(Line));
    }
    // A line may be several texts with a wide gap between them.
    static string Line(string line){
        return string.Concat(Regex.Split(line,@"( {3,}(?:[·→] {3,})?)").Select(Part));
    }
    static string Part(string part){
        string found;
        if(Table.TryGetValue(part,out found))return found;
        // A sentence that ends with the name of a file or the number of a version.
        foreach(var row in Table.Where(r=>r.Key.EndsWith(" ")).OrderByDescending(r=>r.Key.Length))
            if(part.StartsWith(row.Key,StringComparison.Ordinal))return row.Value+Part(part.Substring(row.Key.Length));
        return part;
    }
    public static bool Foreign(string text){
        return text!=null&&text.Any(c=>(c>='\u1ea0'&&c<='\u1ef9')||"àáâãèéêìíòóôõùúýăđĩũơưÀÁÂÃÈÉÊÌÍÒÓÔÕÙÚÝĂĐĨŨƠƯ".IndexOf(c)>=0);
    }
    static readonly Dictionary<string,string> Table=new Dictionary<string,string>{
        // Wizard
        {"Aether Smoke · Thiết lập","Aether Smoke · Setup"},
        {"Tùy chọn Windows","Windows options"},
        {"Tự mở Aether Desktop khi đăng nhập","Open Aether Desktop at sign-in"},
        {"Giữ Alt+Tab của Windows","Keep the Alt+Tab of Windows"},
        {"Sương","Mist"},{"Tĩnh","Still"},{"Than","Coal"},
        {"Khói tĩnh","Still smoke"},{"Theo màn hình","Rate of the screen"},{"GPU tiết kiệm","Easy on the GPU"},
        {"Cài đặt","Install"},
        {"Đóng","Close"},{"Nâng cấp","Upgrade"},{"Kiểm tra và xử lý","Check and repair"},
        {"Quay lại","Back"},{"Để sau","Later"},{"Hủy","Cancel"},
        {"Cảnh","Scene"},
        {"Chuyển động","Motion"},
        {"Tùy chọn","Options"},
        {"Gỡ Aether?","Remove Aether?"},
        {"Đã cài xong","Installed"},
        {"Đã gỡ xong","Removed"},
        {"Có bản mới","A new version"},
        {"Lần nâng cấp trước chưa xong","The last upgrade was not finished"},
        {"Aether đã có trên máy","Aether is installed"},
        {"Chỉ cài cho tài khoản này. Ctrl+Alt+F10 luôn đưa bạn về Windows.","Only for this account. Ctrl+Alt+F10 always takes you back to Windows."},
        {"Mọi mục Windows đều trả lại được khi gỡ.","Every Windows option is put back when you remove Aether."},
        {"Các tùy chọn Windows trở lại như trước. Tệp và không gian của bạn vẫn còn.","The Windows options go back to what they were. Your files and spaces stay."},
        {"Ctrl+Alt+F10 luôn đưa bạn về Windows.","Ctrl+Alt+F10 always takes you back to Windows."},
        {"Có thể cần đăng nhập lại để thấy mọi thay đổi.","You may have to sign in again to see every change."},
        {"Không gian và tùy chọn của bạn giữ nguyên.","Your spaces and options stay as they are."},
        {"Bấm một lần để kiểm tra và hoàn tất.","One click checks and finishes it."},
        {"Mở để dùng, hoặc gỡ khỏi tài khoản này.","Open it, or remove it from this account."},
        {"Aether đang mở sẽ được đóng trước.","The running Aether is closed first."},
        {"Gỡ","Remove"},
        {"Mở Aether","Open Aether"},
        {"Đang cài","Installing"},
        {"Đang nâng cấp","Upgrading"},
        {"Đang kiểm tra","Checking"},
        {"Đang gỡ","Removing"},
        {"Tài khoản này đang đăng nhập thẳng vào Aether. Chạy Aether Shell.exe --unseat trước.","This account signs in straight to Aether. Run Aether Shell.exe --unseat first."},
        // Engine
        {"Giao diện tối cho ứng dụng","Dark apps"},{"Giao diện tối cho Windows","Dark Windows"},
        {"Tắt hiệu ứng trong suốt của Windows","No transparency in Windows"},{"Hiện phần mở rộng tệp","Show file name extensions"},
        {"Mở Explorer tại This PC","Open Explorer at This PC"},{"Giảm chuyển động của Windows","Less motion in Windows"},
        {"Chỉ hiện khung khi kéo cửa sổ","Only a frame while dragging a window"},{"Thêm Aether Files vào menu thư mục","Aether Files in the menu of folders"},
        {"Mở bằng Aether Files","Open with Aether Files"},
        {"Cần đường dẫn tuyệt đối.","An absolute path is needed."},
        {"Không thay đổi liên kết ","Links are not changed: "},
        {"Cần Windows x64.","Windows x64 is needed."},
        {"Cần Windows 10 build 19044 trở lên.","Windows 10 build 19044 or later is needed."},
        {"Đóng các cửa sổ ứng dụng của Aether trước.","Close the app windows of Aether first."},
        {"Thoát Aether đang chạy trước. Trong Desktop, dùng Ctrl+Alt+F10.","Leave the running Aether first. On the desktop, press Ctrl+Alt+F10."},
        {"Cần kiểm tra bản nâng cấp trước.","The last upgrade has to be checked first."},
        {"Đã có bản cài. Hoàn tác bản cũ trước khi thay thế.","Aether is already installed. Undo the old one before replacing it."},
        {"Cần 24 MiB trống trên ổ đích.","24 MiB of free space are needed on the drive."},
        {"Thiếu tài nguyên ","Missing resource "},
        {"Mục lạ trong bản ghi.","An unknown entry in the record."},
        {"Cần kiểm tra thủ công ","Please check by hand "},
        {"Kiểu giá trị khác dự kiến. ","A value of another kind than expected. "},
        {"Tên đã có, giữ nguyên tệp ","The name is taken, the file stays: "},
        {"Tự mở Desktop sau đăng nhập","Open the desktop after sign-in"},{"Có","Yes"},{"Không","No"},
        {"Sao lưu hồ sơ Desktop hiện có.","The desktop profile you have is backed up."},
        {"Mục Aether Files đã có trong menu thư mục.","Aether Files is already in the menu of folders."},
        {"mặc định","default"},
        {"Ctrl+Alt+F10 trả lại taskbar. Chạy lại bộ cài để hoàn tác.","Ctrl+Alt+F10 brings the taskbar back. Run the installer again to undo."},
        {"Tệp đã tồn tại.","The file exists already."},
        {"Đã thay đổi trong lúc cài. ","Changed while installing: "},
        {"Không thể xác minh ","Cannot verify "},
        {"Không có bản cài tương thích để nâng cấp.","There is no installed version that this one can upgrade."},
        {"Cần 32 MiB trống để sao lưu tệp chương trình.","32 MiB of free space are needed to back up the program files."},
        {"Tệp đã thay đổi hoặc có bản sao lưu. Giữ nguyên ","The file was changed or has a backup. Left as it is: "},
        {"Kiểm tra lối tắt ","Please check the shortcut "},
        {"Bản ghi đã thay đổi.","The record was changed."},
        {"Cần bộ cài nâng cấp tương ứng.","The matching upgrade installer is needed."},
        {"Giữ nguyên tệp đã thay đổi. ","A changed file is left as it is: "},
        {"Đã hoàn tất nâng cấp lên ","Finished the upgrade to "},
        {"Đã phục hồi phiên bản ","Went back to version "},
        {"Không tìm thấy bản ghi.","The record was not found."},
        {"Cần hoàn tất phục hồi nâng cấp trước.","The last upgrade has to be put right first."},
        {"Dùng bộ cài phiên bản ","Use the installer of version "},
        {"Chưa khôi phục được ","Not restored yet: "},
        {"Đã khôi phục cấu hình và gỡ Core.","The settings are back and Core is removed."},
        {"Đã giữ các mục thay đổi sau khi cài","Kept, because they were changed after installing"},
    };
 }
}
